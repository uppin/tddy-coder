//! Reading the context manifest straight off a worktree — the I/O half of the manifest rule.
//!
//! What a manifest entry is, and what the smallest re-sync is, are the rules library's
//! (`tddy-sandbox-rules`): [`matches_context_globs`], [`ContextEntry`], [`ContextManifest`] and
//! [`diff_manifests`]. What stays here is the traversal that reads the manifest off the disk, and
//! the chunked hash behind it.

mod git_ignore;
pub(crate) mod links;
pub(crate) mod walk;

use sha2::{Digest, Sha256};
use std::path::Path;
use tddy_git_exec_contract::GitProgram;
use tddy_sandbox_rules::hex_of;

use crate::api::{sha256_hex, ContextEntry, ContextManifest};

use crate::context_manifest::walk::walk_context_files;

/// Bytes held in memory at a time while hashing one file.
///
/// The hash is the only thing wanted from the file, so there is no reason for its length to decide
/// how much memory the walk costs — see [`context_manifest_of_worktree_on`].
const HASH_CHUNK_BYTES: usize = 64 * 1024;

/// `(hash, byte count)` of a file, read through a fixed-size buffer.
///
/// The count comes back rather than being taken from a second `stat` so the two can never disagree:
/// the size a manifest entry advertises is the size of the bytes its hash was taken over.
fn hash_file(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> anyhow::Result<(String, u64)> {
    // The port has no streaming read, so the bytes come whole and are hashed in
    // [`HASH_CHUNK_BYTES`] chunks — the same chunking the buffered reader used.
    let bytes = fs.read(path)?;
    let mut hasher = Sha256::new();
    let mut size_bytes: u64 = 0;
    for buffer in bytes.chunks(HASH_CHUNK_BYTES) {
        let read = buffer.len();
        if read == 0 {
            break;
        }
        hasher.update(&buffer[..read]);
        size_bytes += read as u64;
    }
    Ok((hex_of(&hasher.finalize()), size_bytes))
}

/// Reads the manifest straight off a worktree — the co-located syncer's source, and the
/// codebase daemon's answer to `StreamContextManifest`.
///
/// Two bounds, and both matter on a daemon that runs this once per `worktree.activity` tick:
///
/// - the hash is **streamed** in [`HASH_CHUNK_BYTES`] chunks rather than taken over a
///   `read`-the-whole-file buffer, so a multi-gigabyte artefact that happened to land under
///   `.claude/` costs constant memory instead of its own size;
/// - a file over `max_bytes` is **left out of the manifest entirely**. It has to be: the reader
///   that serves the bytes (`tddy_daemon::context_files::read_context_file_bytes`) refuses over
///   that same cap before its first frame, so advertising the path would produce a manifest
///   whose every consumer then fails on it — and at setup that is a session which cannot start
///   at all. Omitting it is a *narrowing*: the agent sees less guidance, never guidance from
///   somewhere it should not have reached. A file that large is not guidance in any case.
///
/// `fs` is the filesystem port it goes through.
pub fn context_manifest_of_worktree_on(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    root: &Path,
    globs: &[&str],
    guidance_files: &[std::path::PathBuf],
    max_bytes: u64,
) -> anyhow::Result<ContextManifest> {
    let mut entries = Vec::new();
    for file in walk_context_files(git, fs, root, globs, guidance_files)? {
        if let Some(target) = file.symlink_target {
            // A link carries no bytes; its identity is where it points, so retargeting it
            // changes its hash and the diff fetches it although no file's bytes moved.
            entries.push(ContextEntry {
                rel_path: file.rel_path,
                sha256: sha256_hex(target.as_bytes()),
                size_bytes: 0,
                symlink_target: Some(target),
            });
            continue;
        }
        let declared_size = fs.metadata_follow(&file.source)?.len;
        if declared_size > max_bytes {
            log::warn!(
                "context_manifest: {} is {declared_size} byte(s), over the {max_bytes} byte \
                 cap; leaving it out of the manifest",
                file.rel_path
            );
            continue;
        }
        let (sha256, size_bytes) = hash_file(fs, &file.source)?;
        // Re-checked against what was actually read: a file that grew past the cap between the
        // stat and the hash would otherwise be advertised at a size the reader refuses.
        if size_bytes > max_bytes {
            log::warn!(
                "context_manifest: {} grew to {size_bytes} byte(s) while being hashed, over \
                 the {max_bytes} byte cap; leaving it out of the manifest",
                file.rel_path
            );
            continue;
        }
        entries.push(ContextEntry {
            rel_path: file.rel_path,
            sha256,
            size_bytes,
            symlink_target: None,
        });
    }
    Ok(ContextManifest::from_entries(entries))
}
