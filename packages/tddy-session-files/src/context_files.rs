//! The allow-list-gated reader an agent's context directory is synced from.
//!
//! Deliberately **not** [`tddy_worktree_service::worktree_files`]. That reader gates on git's listing, and the gate
//! is load-bearing: it is what keeps a `.gitignore`d `.env`, a credential a build wrote or a private
//! key unreadable. But agent configuration is routinely gitignored — Claude Code writes
//! `.claude/settings.local.json`, and this repo's own `.gitignore` hides `**/.cursor/mcp.json` and
//! `**/.cursor/hooks.json` — so a context sync built on that reader would omit precisely the files
//! the agent reads.
//!
//! So this reader keeps every traversal, containment and symlink guard its sibling applies
//! ([`tddy_worktree_service::worktree_files::validate_rel_path_shape`], the canonicalize-and-contain check) and
//! replaces only the git-listing gate with [`tddy_sandbox::matches_context_globs`].
//!
//! It also asks about **both ends of a symlink** — the name a file is asked for by and the place
//! its target sits in the tree — which is the rule [`tddy_sandbox::ContextManifest::of_worktree`]'s
//! walk applies to the entries it advertises. The two must agree: a reader that asks only about the
//! requested name serves `.claude/creds -> ../.env` under a spelling every glob matches, out of a
//! manifest that correctly never listed it. And the reverse: a file the manifest lists because an
//! allow-listed link pulls it in (`.claude/skills -> ../tools/agent-skills`) is one this reader
//! serves although no glob names its path — decided by [`tddy_sandbox::context_reach`], the
//! walk's own answer, rather than by a second reading of the rule here. That answer carries the
//! walk's git gate (a path reached only through a link is served only if git does not ignore it)
//! and its read-as exclusion (a file readable through any link under a withheld name, such as
//! `.agents/claude/settings.local.json` through `.claude -> .agents/claude`, is refused however a
//! glob names it). And one more: a `CLAUDE.md -> AGENTS.md` is served as the target's bytes under
//! the preamble name, because the walk follows a preamble link rather than listing it.
//!
//! The reader serves one thing the manifest never lists: a glob-named path *through* a directory
//! link (`.claude/skills/tdd/SKILL.md`, where the manifest lists the `.claude/skills` link and the
//! file under its target's own path). That is a superset of the manifest, not a widening of it —
//! the resolved target must still be a file the walk lists, so nothing becomes readable that the
//! manifest does not already carry under another name.
//!
//! **Why swapping that gate is safe: no caller supplies the globs.** They are read from the
//! agent's YAML spec by the daemon that owns the registry and selected by the session's
//! persisted type, so a request can pick a spec's row but cannot name a path set. There is no
//! spelling of a request that widens the readable set to reach `.env`, which is exactly what
//! the git gate was protecting against.
//!
//! One property of the sibling is preserved verbatim and is worth naming, because it constrains the
//! order of the checks below: a path the allow-list does not name is refused with the same code
//! *and the same message* whether or not a file sits there
//! (`worktree_files::resolve_listed_worktree_file`, its comment on the existence map). The gate is
//! therefore asked before anything touches the filesystem.
//!
//! PRD: `docs/ft/daemon/agent-context-sync.md`.

mod worktree_reach;

use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

use tddy_rpc::Status;
use tddy_sandbox::{ContextEntry, ContextManifest, ContextReach};
use tddy_service::proto::session_files::{
    ContextFileBatchChunk, ContextFileChunk, ContextManifestEntry,
};

use crate::context_files::worktree_reach::resolve_allow_listed_context_file;
use crate::context_files::worktree_reach::WorktreeReach;
use tddy_daemon_kernel::HOST_DOCUMENT_FRAME_BYTES;

/// Bytes of file content carried per `StreamReadContextFile` frame.
///
/// Defined *as* [`HOST_DOCUMENT_FRAME_BYTES`] rather than as the same number, for the reason
/// `EXEC_TOOL_FRAME_BYTES` gives: the budget is a property of the transport, not of what rides on
/// it, and two constants free to drift would be two answers to one question. Staying under
/// `tddy_livekit::chunking::MAX_CHUNK_FRAME_BYTES` is what keeps a context read off the chunking
/// codec entirely — one fewer layer between an agent and its `CLAUDE.md`.
pub const CONTEXT_FILE_FRAME_BYTES: usize = HOST_DOCUMENT_FRAME_BYTES;

/// The shared context globs a session with no agent of its own syncs (`workspace`, and any
/// session type no spec stands for): narrower than any agent's row, never the union of them.
pub const SHARED_CONTEXT_GLOBS: &[&str] = &["AGENTS.md", ".agents/**"];

/// The context globs a session syncs, from the globs its agent's spec declares
/// (`coding_agent.context_globs`), resolved by the caller that owns the registry.
///
/// No caller supplies globs of its own choosing: they come from the daemon's spec registry,
/// keyed by the session's persisted type, so a request can pick a spec's row but cannot name
/// a path set. `spec_globs` is `None` for a session with no agent (`workspace`, an unknown
/// type), which syncs only the shared base.
pub fn context_globs(spec_globs: Option<&[String]>) -> Vec<String> {
    spec_globs.map(|globs| globs.to_vec()).unwrap_or_else(|| {
        SHARED_CONTEXT_GLOBS
            .iter()
            .map(ToString::to_string)
            .collect()
    })
}

/// Which agent a **session**'s context allow-list belongs to, read from what the daemon
/// persisted about it rather than from what the caller asked for.
///
/// This is the authoritative answer, and the reason it exists is a widening the request field
/// would otherwise permit. `ReadContextFileRequest.agent` and `ContextManifestRequest.agent`
/// are caller-chosen and authorization is per OS user, not per session, so a caller holding a
/// valid token for one session could name another agent and be served its row. Trusting the
/// field makes the enforced bound the *union* of every spec row instead of the session's own.
///
/// Two persisted facts decide it, in this order:
///
/// 1. **A paired agent means the split path.** The codebase half of a split placement is
///    persisted as a `workspace` session — it runs no agent of its own — while the agent it
///    stands in for lives on another daemon. What is recorded here is the back-pointer to
///    that agent ([`tddy_core::paired_agent`], written with the session precisely so it
///    cannot be stamped on later). The caller resolves [`SessionContextAgent::Paired`] to
///    the split agent its registry offers; deriving it from the pairing rather than from
///    `req.agent` keeps the answer a property of what this daemon wrote down.
/// 2. **Otherwise the session's own type**, which the caller resolves to the agent that declares
///    it (`CodingAgentRegistry::for_session_type`); a `workspace` session nobody is paired with
///    runs no agent and gets the shared base.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionContextAgent {
    /// The workspace half of a split placement: the agent lives on another daemon.
    Paired,
    /// The session's own recorded session type, or `None` for a session with no agent (the no-agent
    /// session type, or none recorded). The caller's registry names the agent that declares it.
    Own(Option<String>),
}

/// See [`SessionContextAgent`].
pub fn context_agent_for_session(meta: &tddy_core::SessionMetadata) -> SessionContextAgent {
    if tddy_core::paired_agent(meta).is_some() {
        return SessionContextAgent::Paired;
    }
    let session_type = meta.session_type.as_deref().unwrap_or_default().trim();
    SessionContextAgent::Own(
        Some(session_type)
            .filter(|session_type| {
                !session_type.is_empty() && !tddy_workflow::is_no_agent_session_type(session_type)
            })
            .map(str::to_string),
    )
}

/// Every allow-listed path under `worktree_root`, with the hash that says whether it moved.
///
/// The walk is [`ContextManifest::of_worktree`]'s, shared with the copier and the syncer on purpose:
/// a second traversal with its own idea of containment is how a manifest ends up advertising a path
/// the reader then refuses. A symlink travels as a link, its `symlink_target` set; one whose target
/// escapes the root or is withheld is skipped there, so it is absent here too.
///
/// `max_bytes` is the same `max_attachment_bytes` [`read_context_file_bytes`] refuses over, and is
/// passed for exactly that reason: a manifest advertising a path this host's own reader would then
/// refuse is a setup fetch that cannot complete, so an over-cap file is left out of the manifest
/// rather than promised and denied.
pub fn context_manifest(
    git: &GitProgram,
    worktree_root: &Path,
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
) -> Result<Vec<ContextManifestEntry>, Status> {
    log::debug!(
        "context_manifest: worktree_root={worktree_root:?} globs={globs:?} max_bytes={max_bytes}"
    );
    let manifest = ContextManifest::of_worktree_on(
        git,
        &tddy_fs::DiskFs,
        worktree_root,
        globs,
        guidance_files,
        max_bytes,
    )
    .map_err(|e| {
        log::error!("context_manifest: walking {worktree_root:?} failed: {e}");
        Status::internal(format!("failed to build context manifest: {e}"))
    })?;
    let entries: Vec<ContextManifestEntry> = manifest
        .entries()
        .iter()
        .map(context_entry_to_wire)
        .collect();
    log::info!(
        "context_manifest: {} allow-listed path(s) under {worktree_root:?}",
        entries.len()
    );
    Ok(entries)
}

/// One manifest entry as `ContextManifestEntry` carries it.
///
/// The wire spells "an ordinary file" as an empty `symlink_target`; this and
/// [`context_entry_from_wire`] are the only two places that spelling is written and read, so the
/// codebase host and the split client cannot disagree about which entries are links.
pub fn context_entry_to_wire(entry: &ContextEntry) -> ContextManifestEntry {
    ContextManifestEntry {
        rel_path: entry.rel_path.clone(),
        sha256: entry.sha256.clone(),
        size_bytes: entry.size_bytes,
        symlink_target: entry.symlink_target.clone().unwrap_or_default(),
    }
}

/// The inverse of [`context_entry_to_wire`]: an empty `symlink_target` is an ordinary file.
pub fn context_entry_from_wire(entry: ContextManifestEntry) -> ContextEntry {
    ContextEntry {
        rel_path: entry.rel_path,
        sha256: entry.sha256,
        size_bytes: entry.size_bytes,
        symlink_target: (!entry.symlink_target.is_empty()).then_some(entry.symlink_target),
    }
}

/// The raw bytes of one allow-listed path, or why it may not be read.
///
/// Mirrors [`tddy_worktree_service::worktree_files::read_worktree_file_bytes`] in everything but the gate, including
/// the size refusal: `max_bytes` is measured with a `stat` and refused **before** the read, because
/// a caller cannot tell a truncated file from a whole one once the frames have started, and a
/// truncated `CLAUDE.md` is a wrong `CLAUDE.md` — it silently drops the project's last rule.
pub fn read_context_file_bytes(
    git: &GitProgram,
    worktree_root: &Path,
    rel_path: &str,
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
) -> Result<Vec<u8>, Status> {
    read_context_file_bytes_on(
        git,
        &tddy_fs::DiskFs,
        worktree_root,
        rel_path,
        globs,
        guidance_files,
        max_bytes,
    )
}

/// [`read_context_file_bytes`] through the filesystem port.
pub fn read_context_file_bytes_on(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    worktree_root: &Path,
    rel_path: &str,
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
) -> Result<Vec<u8>, Status> {
    log::debug!(
        "read_context_file_bytes: worktree_root={worktree_root:?} rel_path={rel_path:?} \
         max_bytes={max_bytes}"
    );
    read_one_context_file(
        fs,
        worktree_root,
        rel_path,
        globs,
        max_bytes,
        &mut WorktreeReach::of(git, worktree_root, globs, guidance_files),
    )
}

/// [`read_context_file_bytes`], answered from a walk already taken — the one the caller's manifest
/// came from — rather than a fresh one. A source serving a tick calls this once per file it fetches,
/// so the tick costs one walk instead of one per file, and its reads can reach nothing the manifest
/// it is serving did not.
pub fn read_context_file_bytes_within(
    git: &GitProgram,
    worktree_root: &Path,
    rel_path: &str,
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
    reach: &ContextReach,
) -> Result<Vec<u8>, Status> {
    read_context_file_bytes_within_on(
        git,
        &tddy_fs::DiskFs,
        worktree_root,
        rel_path,
        globs,
        guidance_files,
        max_bytes,
        reach,
    )
}

/// [`read_context_file_bytes_within`] through the filesystem port.
#[allow(clippy::too_many_arguments)]
pub fn read_context_file_bytes_within_on(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    worktree_root: &Path,
    rel_path: &str,
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
    reach: &ContextReach,
) -> Result<Vec<u8>, Status> {
    read_one_context_file(
        fs,
        worktree_root,
        rel_path,
        globs,
        max_bytes,
        &mut WorktreeReach::already_walked(git, worktree_root, globs, guidance_files, reach),
    )
}

fn read_one_context_file(
    fs: &dyn tddy_fs::Fs,
    worktree_root: &Path,
    rel_path: &str,
    globs: &[&str],
    max_bytes: u64,
    reach: &mut WorktreeReach<'_>,
) -> Result<Vec<u8>, Status> {
    let canonical_file =
        resolve_allow_listed_context_file(fs, worktree_root, rel_path, globs, reach)?;
    sized_context_file(fs, &canonical_file, rel_path, max_bytes)?;

    let bytes = fs.read(&canonical_file).map_err(|e| {
        log::error!("read_context_file_bytes: read {canonical_file:?} failed: {e}");
        Status::internal(format!("failed to read context file: {e}"))
    })?;
    log::info!(
        "read_context_file_bytes: read {} byte(s) from {rel_path:?}",
        bytes.len()
    );
    Ok(bytes)
}

/// The raw bytes of several allow-listed paths, or why none of them may be read.
///
/// This exists because of what setup sync costs without it. Populating a split session's context
/// directory reads *every* allow-listed path before the agent process exists, and one round trip
/// per file turns a 120-file `.claude/skills/` tree into 121 sequential peer calls — around eighteen
/// seconds of dead time on a 150 ms link, and 121 separate chances to trip `PEER_FORWARD_TIMEOUT`,
/// where an ordinary split start used to make no extra peer calls at all.
///
/// Every gate [`read_context_file_bytes`] applies is applied here per path, in the same order and
/// with the same statuses — this is that function's loop body, not a second reader with its own
/// idea of what may be read.
///
/// Two properties are the batch's own, and both are refusals:
///
/// - **Nothing is served unless everything can be.** One unlisted, missing or over-cap path fails
///   the whole call before a byte is read. A partially served batch would leave the caller unable
///   to tell "the project does not ship that file" from "this host would not serve it", and the
///   setup sync this feeds must fail loudly rather than start an agent against guidance with a hole
///   in it (PRD § Failure is loud at setup).
/// - **The aggregate is capped, and measured before the read.** The single-file path bounds one
///   file by `max_bytes`; a batch could otherwise ask for a thousand files just under it and name
///   this host's allocation size. The sum is checked against the same cap the split client applies
///   to the manifest it derived these paths from, so both ends refuse the same set.
pub fn read_context_files_bytes(
    git: &GitProgram,
    worktree_root: &Path,
    rel_paths: &[String],
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
) -> Result<Vec<(String, Vec<u8>)>, Status> {
    read_context_files_bytes_on(
        git,
        &tddy_fs::DiskFs,
        worktree_root,
        rel_paths,
        globs,
        guidance_files,
        max_bytes,
    )
}

/// [`read_context_files_bytes`] through the filesystem port.
pub fn read_context_files_bytes_on(
    git: &GitProgram,
    fs: &dyn tddy_fs::Fs,
    worktree_root: &Path,
    rel_paths: &[String],
    globs: &[&str],
    guidance_files: &[PathBuf],
    max_bytes: u64,
) -> Result<Vec<(String, Vec<u8>)>, Status> {
    log::debug!(
        "read_context_files_bytes: worktree_root={worktree_root:?} paths={} max_bytes={max_bytes}",
        rel_paths.len()
    );
    if rel_paths.is_empty() {
        return Err(Status::invalid_argument(
            "a context file batch must name at least one path",
        ));
    }
    // A repeated path would be served as two runs of frames under one `rel_path`, which is the one
    // thing the stream's reassembly contract says cannot happen — and it would be charged twice
    // against the aggregate cap. Both are caller defects, so this is a refusal rather than a
    // silent de-duplication.
    let mut seen = std::collections::HashSet::with_capacity(rel_paths.len());
    if let Some(repeated) = rel_paths.iter().find(|path| !seen.insert(*path)) {
        return Err(Status::invalid_argument(format!(
            "the context file batch names {repeated:?} more than once"
        )));
    }

    // Resolved and sized first, all of them, before a single `read`: the aggregate refusal has to
    // happen before any bytes are held, and so does the per-path gate — a caller must not learn
    // that the first ten paths were readable from how far the call got.
    let mut resolved: Vec<(&String, PathBuf)> = Vec::with_capacity(rel_paths.len());
    let mut total_bytes: u64 = 0;
    // One walk for the whole batch.
    let mut reach = WorktreeReach::of(git, worktree_root, globs, guidance_files);
    for rel_path in rel_paths {
        let canonical_file =
            resolve_allow_listed_context_file(fs, worktree_root, rel_path, globs, &mut reach)?;
        let byte_size = sized_context_file(fs, &canonical_file, rel_path, max_bytes)?;
        total_bytes = total_bytes.saturating_add(byte_size);
        if total_bytes > max_bytes {
            log::warn!(
                "read_context_files_bytes: refused a batch of {} path(s) totalling more than the \
                 {max_bytes} byte cap at {rel_path:?}",
                rel_paths.len()
            );
            return Err(Status::invalid_argument(format!(
                "the context file batch is over {total_bytes} bytes, over the {max_bytes} byte \
                 limit"
            )));
        }
        resolved.push((rel_path, canonical_file));
    }

    let mut files: Vec<(String, Vec<u8>)> = Vec::with_capacity(resolved.len());
    let mut read_bytes: u64 = 0;
    for (rel_path, canonical_file) in resolved {
        let bytes = fs.read(&canonical_file).map_err(|e| {
            log::error!("read_context_files_bytes: read {canonical_file:?} failed: {e}");
            Status::internal(format!("failed to read context file {rel_path}: {e}"))
        })?;
        // Re-measured against what was actually read. The sizes above came from a `stat`, and a
        // file that grew between the two would otherwise carry the batch past the cap the caller
        // was promised it stayed under.
        read_bytes = read_bytes.saturating_add(bytes.len() as u64);
        if bytes.len() as u64 > max_bytes || read_bytes > max_bytes {
            log::warn!(
                "read_context_files_bytes: refused the batch: {rel_path:?} grew while it was being \
                 read, past the {max_bytes} byte cap"
            );
            return Err(Status::invalid_argument(format!(
                "context file {rel_path} grew past the {max_bytes} byte limit while being read"
            )));
        }
        files.push((rel_path.clone(), bytes));
    }
    log::info!(
        "read_context_files_bytes: read {} path(s), {read_bytes} byte(s) from {worktree_root:?}",
        files.len()
    );
    Ok(files)
}

/// The size of one already-resolved context file, refusing anything that is not a servable file.
///
/// Shared by the single read and the batch so the two cannot drift: same "not a regular file"
/// refusal, same cap, same statuses, and the cap measured with a `stat` before any bytes are held.
fn sized_context_file(
    fs: &dyn tddy_fs::Fs,
    canonical_file: &Path,
    rel_path: &str,
    max_bytes: u64,
) -> Result<u64, Status> {
    // `metadata_follow`, as before: the walk follows a link.
    let metadata = fs.metadata_follow(canonical_file).map_err(|e| {
        log::error!("sized_context_file: metadata {canonical_file:?} failed: {e}");
        Status::internal(format!("failed to size context file: {e}"))
    })?;
    // `.claude` is itself named by `.claude/**`-adjacent spellings and a directory can be reached
    // by a glob like `.agents/*`, so "allow-listed and inside the root" does not imply "a file".
    // Asked for one, a read fails with `Is a directory`, which would surface as an
    // INTERNAL — a request the caller got wrong reported as a fault on this host.
    if metadata.kind != tddy_fs::FsKind::File {
        log::warn!("sized_context_file: refused {rel_path:?}: not a regular file");
        return Err(Status::invalid_argument(format!(
            "{rel_path} is not a regular file"
        )));
    }
    let byte_size = metadata.len;
    if byte_size > max_bytes {
        log::warn!(
            "sized_context_file: refused {rel_path:?} at {byte_size} byte(s), over the {max_bytes} \
             byte cap"
        );
        return Err(Status::invalid_argument(format!(
            "context file is {byte_size} bytes, over the {max_bytes} byte limit"
        )));
    }
    Ok(byte_size)
}

/// Split a context file into ordered [`CONTEXT_FILE_FRAME_BYTES`] frames.
///
/// Every frame repeats the file's full size, so a reader knows the total from the first one and can
/// tell a completed stream from a truncated one without counting frames. A zero-byte file still
/// yields exactly one (empty) frame — the discipline `worktree_file_frames` already follows, so
/// "the file is empty" never has to be told apart from "the stream produced nothing".
pub fn context_file_frames(bytes: &[u8]) -> Vec<ContextFileChunk> {
    let total_byte_size = bytes.len() as u64;
    let mut frames: Vec<ContextFileChunk> = bytes
        .chunks(CONTEXT_FILE_FRAME_BYTES)
        .map(|chunk| ContextFileChunk {
            data: chunk.to_vec(),
            total_byte_size,
        })
        .collect();
    if frames.is_empty() {
        frames.push(ContextFileChunk {
            data: Vec::new(),
            total_byte_size,
        });
    }
    frames
}

/// Frame a whole batch: every file's frames, in the order the files were read, each tagged with the
/// path it belongs to.
///
/// Two properties a client depends on, both produced here rather than assumed:
///
/// - **at least one frame per file**, so an empty file is one empty frame rather than nothing at
///   all — the single-file reader's rule, and the reason "the file is empty" never has to be told
///   apart from "the bytes never came";
/// - **`end_of_file` on the last frame of each file**, so the boundary is stated rather than
///   inferred from a byte count that a truncated stream would also satisfy on its way to a total it
///   never reaches.
///
/// Frames of one file stay consecutive, which is what lets a client append into one buffer per path
/// without holding every partial file at once.
pub fn context_file_batch_frames(files: &[(String, Vec<u8>)]) -> Vec<ContextFileBatchChunk> {
    let mut frames = Vec::new();
    for (rel_path, bytes) in files {
        let total_byte_size = bytes.len() as u64;
        let mut chunks: Vec<&[u8]> = bytes.chunks(CONTEXT_FILE_FRAME_BYTES).collect();
        if chunks.is_empty() {
            chunks.push(&[]);
        }
        let last_index = chunks.len() - 1;
        for (index, chunk) in chunks.into_iter().enumerate() {
            frames.push(ContextFileBatchChunk {
                rel_path: rel_path.clone(),
                data: chunk.to_vec(),
                total_byte_size,
                end_of_file: index == last_index,
            });
        }
    }
    frames
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A caller's spec globs are the row a session syncs, as given.
    #[test]
    fn spec_globs_are_served_as_given() {
        // Given one agent's spec row (as its YAML declares it)
        let row: Vec<String> = ["AGENTS.md", ".cursor/**"]
            .iter()
            .map(ToString::to_string)
            .collect();

        // When
        let globs = context_globs(Some(&row));

        // Then
        assert!(globs.contains(&".cursor/**".to_string()), "got {globs:?}");
    }

    /// A session with no agent falls to the shared base — narrower than any agent's list,
    /// never the union of them.
    #[test]
    fn a_session_with_no_agent_falls_to_the_shared_base() {
        // When
        let globs = context_globs(None);

        // Then
        assert!(!globs.contains(&".cursor/**".to_string()), "got {globs:?}");
        assert!(!globs.contains(&".claude/**".to_string()), "got {globs:?}");
        assert!(globs.contains(&"AGENTS.md".to_string()), "got {globs:?}");
    }

    /// A session's own type names its agent by stripping the `-cli` session-type suffix.
    #[test]
    fn a_sessions_own_type_names_its_agent() {
        // Given
        let meta: tddy_core::SessionMetadata = serde_json::from_value(serde_json::json!({
            "session_id": "s1",
            "project_id": "p1",
            "created_at": "2026-01-01T00:00:00Z",
            "updated_at": "2026-01-01T00:00:00Z",
            "status": "running",
            "session_type": "cursor-cli",
        }))
        .expect("a session record deserializes");

        // Then
        assert_eq!(
            context_agent_for_session(&meta),
            SessionContextAgent::Own(Some("cursor-cli".to_string()))
        );
    }
}
