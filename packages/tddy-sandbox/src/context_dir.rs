//! The directory an agent gets as its working directory when the codebase is managed.
//!
//! It looks like a repository and is not one: it holds only what the session's backend reads for
//! guidance, copied out of the *target* repo under that backend's glob allow-list. The one thing
//! standing between an agent and that mismatch is the preamble — the rules library's
//! (`tddy-sandbox-rules`) — which leads `CLAUDE.md`/`AGENTS.md` rather than trailing them: the
//! rule that the codebase is elsewhere has to be read before the project's own thousands of words,
//! not after. Writing it into the directory, and the copying and the staleness rewriting around
//! it, is what lives here.
//!
//! PRD: docs/ft/daemon/agent-context-sync.md

use std::collections::HashSet;
use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

use crate::context_manifest::links::{create_context_link_on, prepare_context_write_on};
use crate::context_manifest::walk::walk_context_files;
#[cfg(test)]
use crate::MANAGED_CODEBASE_PREAMBLE;
use crate::{
    managed_codebase_preamble, prepend_preamble, with_stale_marker, without_stale_marker,
    SubagentReplacement,
};

/// Tells the agent, where it reads, that the guidance may have drifted.
///
/// A re-sync that fails leaves the session running — dropping a working session over a transient
/// link failure would be worse than the staleness — so the warning is how the agent learns not to
/// trust what it is reading. Files the context dir does not have are left alone: the marker belongs
/// to the guidance that is there, not to a file the backend never asked for.
///
/// `fs` is the filesystem port it goes through.
pub fn mark_context_stale_on(
    fs: &dyn tddy_fs_contract::Fs,
    context_dir: &Path,
    guidance_files: &[PathBuf],
) -> anyhow::Result<()> {
    rewrite_preamble_files(fs, context_dir, guidance_files, with_stale_marker)
}

/// Withdraws the staleness line after a re-sync succeeds.
///
/// `fs` is the filesystem port it goes through.
pub fn clear_context_stale_on(
    fs: &dyn tddy_fs_contract::Fs,
    context_dir: &Path,
    guidance_files: &[PathBuf],
) -> anyhow::Result<()> {
    rewrite_preamble_files(fs, context_dir, guidance_files, without_stale_marker)
}

fn rewrite_preamble_files(
    fs: &dyn tddy_fs_contract::Fs,
    context_dir: &Path,
    guidance_files: &[PathBuf],
    rewrite: impl Fn(&str) -> String,
) -> anyhow::Result<()> {
    for filename in guidance_files {
        let path = context_dir.join(filename);
        if !fs.exists(&path) {
            continue;
        }
        let content = fs.read_to_string(&path)?;
        let rewritten = rewrite(&content);
        if rewritten != content {
            fs.write(&path, rewritten.as_bytes())?;
        }
    }
    Ok(())
}

/// RAII wrapper for a context directory used inside the sandbox.
pub struct SandboxContextDir {
    dir: tempfile::TempDir,
}

impl SandboxContextDir {
    /// Creates a temp context dir holding everything in `source_dir` that `globs` names, with the
    /// managed-codebase preamble leading `CLAUDE.md` and `AGENTS.md`.
    ///
    /// `globs` is the session backend's allow-list, so a Cursor session gets `.cursor/` and a
    /// Claude one does not. Nothing else in the repository is copied.
    ///
    /// `fs` is the filesystem port it goes through.
    pub fn create_on(
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        source_dir: &Path,
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<Self> {
        Self::create_with_subagent_on(git, fs, source_dir, &[], globs, guidance_files)
    }

    /// Like [`Self::create_on`], but the preamble names each entry in `replacements` next to the exec
    /// tools it replaces for this session (see [`managed_codebase_preamble`]).
    ///
    /// `fs` is the filesystem port it goes through.
    #[allow(clippy::too_many_arguments)]
    pub fn create_with_subagent_on(
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        source_dir: &Path,
        replacements: &[SubagentReplacement<'_>],
        globs: &[&str],
        guidance_files: &[PathBuf],
    ) -> anyhow::Result<Self> {
        let dir = tempfile::tempdir()?;
        fill_context_dir_on(
            git,
            fs,
            dir.path(),
            source_dir,
            replacements,
            globs,
            guidance_files,
        )?;

        Ok(Self { dir })
    }

    pub fn path(&self) -> &Path {
        self.dir.path()
    }
}

/// Fill `dest` — the caller's, a directory it holds and drops — with everything `globs` names out
/// of `source_dir`, the managed-codebase preamble leading `CLAUDE.md` and `AGENTS.md`.
///
/// `fs` is the filesystem port it goes through. This is what [`SandboxContextDir::create_on`] and
/// the `:api`'s [`ContextDirBuilder`] both run; the temp dir's lifetime stays with whoever
/// created it.
pub(crate) fn fill_context_dir_on(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    dest: &Path,
    source_dir: &Path,
    replacements: &[SubagentReplacement<'_>],
    globs: &[&str],
    guidance_files: &[PathBuf],
) -> anyhow::Result<()> {
    copy_context_from_repo_on(git, fs, source_dir, dest, globs, guidance_files)?;

    let preamble = managed_codebase_preamble(replacements, guidance_files);
    for filename in guidance_files {
        let dest_file = dest.join(filename);
        let body = if fs.exists(&dest_file) {
            fs.read_to_string(&dest_file)?
        } else {
            String::new()
        };
        fs.write(&dest_file, prepend_preamble(&preamble, &body).as_bytes())?;
    }

    Ok(())
}

/// Copy everything `globs` names out of a repo/worktree into a context directory.
///
/// The result stays writable. Re-sync writes into the live directory for as long as the session
/// runs, and freezing it at 0444 would buy nothing anyway: the agent is held out by the jail's
/// read-only mount and by the native-tool disallowlist, neither of which reads the file mode.
///
/// `fs` is the filesystem port it goes through.
pub fn copy_context_from_repo_on(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    source: &Path,
    dest: &Path,
    globs: &[&str],
    guidance_files: &[PathBuf],
) -> anyhow::Result<()> {
    fs.create_dir_all(dest)?;
    for file in walk_context_files(git, fs, source, globs, guidance_files)? {
        // Never through a link this loop already recreated ([`prepare_context_write`]).
        let target = prepare_context_write_on(fs, dest, &file.rel_path)?;
        // A link is recreated rather than copied through, as the syncer does, so the directory a
        // co-located agent reads has the same shape as the one a split agent reads. Its target is
        // listed as entries of its own and arrives in this same loop.
        if let Some(link_target) = &file.symlink_target {
            create_context_link_on(fs, &target, &file.rel_path, link_target)?;
            continue;
        }
        fs.copy(&file.source, &target)?;
        ensure_owner_writable(fs, &target)?;
    }
    Ok(())
}

/// `fs::copy` carries the source mode across, so a target repo that keeps its `CLAUDE.md` read-only
/// would hand the syncer a copy it cannot update on the next tick.
fn ensure_owner_writable(fs: &dyn tddy_fs_contract::Fs, path: &Path) -> anyhow::Result<()> {
    // Unix: add the owner-write bit when it is missing. Off Unix the port reports no mode,
    // and there is no read-only bit to clear through it — the `set_mode` is the whole of it.
    let mode = fs.metadata_follow(path)?.mode.unwrap_or(0);
    if mode & 0o200 == 0 {
        fs.set_mode(path, mode | 0o200)?;
    }
    Ok(())
}

/// Recursively copy a file or directory tree, following symlinks with cycle detection.
///
/// `fs` is the filesystem port it goes through.
pub fn copy_tree_on(fs: &dyn tddy_fs_contract::Fs, src: &Path, dst: &Path) -> anyhow::Result<()> {
    copy_tree_inner(fs, src, dst, None, &mut HashSet::new())
}

/// Like [`copy_tree_on`] but skips symlinks that resolve outside `root` (prevents copying `node_modules` via `.claude` links).
///
/// `fs` is the filesystem port it goes through.
pub fn copy_tree_within_root_on(
    fs: &dyn tddy_fs_contract::Fs,
    src: &Path,
    dst: &Path,
    root: &Path,
    visited: &mut HashSet<PathBuf>,
) -> anyhow::Result<()> {
    let root = fs.canonicalize(root)?;
    copy_tree_inner(fs, src, dst, Some(&root), visited)
}

#[cfg(unix)]
fn read_link(path: &Path) -> anyhow::Result<PathBuf> {
    use std::os::unix::ffi::OsStrExt as _;
    let c_path = std::ffi::CString::new(path.as_os_str().as_bytes())
        .map_err(|_| anyhow::anyhow!("path contains NUL: {}", path.display()))?;
    let mut buffer = vec![0u8; 4096];
    let length =
        unsafe { libc::readlink(c_path.as_ptr(), buffer.as_mut_ptr().cast(), buffer.len()) };
    if length < 0 {
        return Err(std::io::Error::last_os_error().into());
    }
    buffer.truncate(length as usize);
    Ok(PathBuf::from(
        <std::ffi::OsString as std::os::unix::ffi::OsStringExt>::from_vec(buffer),
    ))
}

#[cfg(not(unix))]
fn read_link(path: &Path) -> anyhow::Result<PathBuf> {
    anyhow::bail!("symlinks unsupported on this platform: {}", path.display())
}

fn copy_tree_inner(
    fs: &dyn tddy_fs_contract::Fs,
    src: &Path,
    dst: &Path,
    root: Option<&Path>,
    visited: &mut HashSet<PathBuf>,
) -> anyhow::Result<()> {
    // `metadata`, so a link is seen as a link rather than as whatever it points at.
    let meta = fs.metadata(src)?;
    if meta.kind == tddy_fs_contract::FsKind::Symlink {
        // `libc::readlink` directly: the port has no link-reading operation, and reading a
        // link's spelling is a name-space act, not file content.
        let target = read_link(src)?;
        let resolved = if target.is_absolute() {
            target
        } else {
            src.parent()
                .ok_or_else(|| anyhow::anyhow!("symlink without parent: {}", src.display()))?
                .join(target)
        };
        let canonical = fs.canonicalize(&resolved).unwrap_or(resolved);
        if let Some(root) = root {
            if !canonical.starts_with(root) {
                return Ok(());
            }
        }
        if !visited.insert(canonical.clone()) {
            return Ok(());
        }
        return copy_tree_inner(fs, &canonical, dst, root, visited);
    }
    if meta.kind == tddy_fs_contract::FsKind::Dir {
        fs.create_dir_all(dst)?;
        for entry in fs.read_dir(src)? {
            let name = entry
                .file_name()
                .map(|n| n.to_os_string())
                .unwrap_or_default();
            copy_tree_inner(fs, &entry, &dst.join(name), root, visited)?;
        }
        Ok(())
    } else if meta.kind == tddy_fs_contract::FsKind::File {
        if let Some(parent) = dst.parent() {
            fs.create_dir_all(parent)?;
        }
        fs.copy(src, dst)?;
        Ok(())
    } else {
        Ok(())
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::SandboxSpec;
    use tddy_workspace_bins::git_stub::git_program;

    /// The guidance files a session's spec declares, as test data.
    fn guidance_files() -> Vec<PathBuf> {
        vec![PathBuf::from("CLAUDE.md"), PathBuf::from("AGENTS.md")]
    }

    /// The allow-list a Claude session syncs, spelled out here so these tests stay independent of
    /// tddy-core's per-backend table.
    const CLAUDE_GLOBS: &[&str] = &[
        "CLAUDE.md",
        "AGENTS.md",
        ".claude/**",
        ".mcp.json",
        ".agents/**",
    ];

    #[test]
    fn the_context_dirs_claude_md_leads_with_the_preamble_and_keeps_the_repos_own_text() {
        // Given
        let source_dir = tempfile::tempdir().unwrap();
        std::fs::write(
            source_dir.path().join("CLAUDE.md"),
            "# CLAUDE.md\n\nOriginal instructions.\n",
        )
        .unwrap();

        // When
        let ctx = SandboxContextDir::create_on(
            &git_program(),
            &tddy_fs_testing::DiskFs,
            source_dir.path(),
            CLAUDE_GLOBS,
            &guidance_files(),
        )
        .expect("create must succeed");
        let claude_md =
            std::fs::read_to_string(ctx.path().join("CLAUDE.md")).expect("CLAUDE.md must exist");

        // Then
        assert!(claude_md.starts_with(MANAGED_CODEBASE_PREAMBLE.trim_start()));
        assert!(claude_md.contains("Original instructions."));
        assert!(claude_md.contains("mcp__tddy-tools__"));
    }

    // ─── managed_codebase_preamble / create_with_subagent ───────────────────────
    //
    // Feature: docs/ft/coder/managed-codebase-subagents.md § Tool replacement (criterion 16)
    // Changeset: docs/dev/1-WIP/2026-07-02-changeset-subagent-tool-replacement.md

    /// With no replaced tools, the rendered preamble is the constant itself — no enforcement
    /// paragraph, and every exec tool (including Grep/Glob) is still advertised as available.
    #[test]
    fn preamble_with_no_replaced_tools_is_the_static_constant() {
        // When
        let rendered = managed_codebase_preamble(&[], &[]);

        // Then
        assert_eq!(rendered, MANAGED_CODEBASE_PREAMBLE);
    }

    /// A single agent's replaced set names it and the specific tools it replaces, and states
    /// those tools are not available directly.
    #[test]
    fn preamble_single_agent_names_the_agent_and_its_tools() {
        // When
        let rendered = managed_codebase_preamble(
            &[SubagentReplacement {
                name: "explorer",
                replaced: &["Grep", "Glob"],
            }],
            &[],
        );

        // Then
        assert!(
            rendered.contains("explorer"),
            "preamble must name the replacing subagent: {rendered}"
        );
        assert!(
            rendered.contains("Grep") && rendered.contains("Glob"),
            "preamble must name the replaced tools: {rendered}"
        );
        assert!(
            rendered.contains("not available") || rendered.contains("NOT available"),
            "preamble must state the replaced tools are unavailable directly: {rendered}"
        );
    }

    /// With two agents each replacing different tools, the preamble names each agent next to its
    /// own tools — not a flat, unattributed union.
    #[test]
    fn preamble_renders_per_agent_breakdown_for_multiple_agents() {
        // When
        let rendered = managed_codebase_preamble(
            &[
                SubagentReplacement {
                    name: "explorer",
                    replaced: &["Grep", "Glob"],
                },
                SubagentReplacement {
                    name: "my-linter",
                    replaced: &["ReadLints"],
                },
            ],
            &[],
        );

        // Then
        assert!(
            rendered.contains("explorer") && rendered.contains("my-linter"),
            "preamble must name both agents: {rendered}"
        );
        assert!(
            rendered.contains("Grep")
                && rendered.contains("Glob")
                && rendered.contains("ReadLints"),
            "preamble must name every replaced tool: {rendered}"
        );
        assert!(
            rendered.contains("agent:"),
            "preamble must hint how to address a specific agent when more than one replaces \
             something: {rendered}"
        );
    }

    /// A replaced `Shell` renders the session-action guidance (request_action → invoke_action,
    /// naming the authoring agent) instead of the generic subagent-delegation hint — the actions
    /// surface, not `subagent_prompt`, is how commands run in that session.
    /// Feature: docs/ft/coder/no-bash-mode.md
    #[test]
    fn preamble_renders_the_session_action_surface_for_a_replaced_shell() {
        // When
        let rendered = managed_codebase_preamble(
            &[SubagentReplacement {
                name: "action-author",
                replaced: &["Shell"],
            }],
            &[],
        );

        // Then — the actions surface is described and attributed to the author
        for needle in [
            "request_action",
            "list_actions",
            "invoke_action",
            "action-author",
        ] {
            assert!(
                rendered.contains(needle),
                "preamble must mention {needle}: {rendered}"
            );
        }
        // And — Shell is not presented as subagent-delegated prompt work
        assert!(
            !rendered.contains("Shell — handled by"),
            "a replaced Shell must not use the generic delegation clause: {rendered}"
        );
    }

    /// An agent replacing Shell *and* other tools splits cleanly: the other tools get the
    /// generic delegation clause, Shell gets the session-action paragraph.
    #[test]
    fn preamble_splits_shell_from_an_agents_other_replacements() {
        // When
        let rendered = managed_codebase_preamble(
            &[SubagentReplacement {
                name: "do-everything",
                replaced: &["Shell", "Grep"],
            }],
            &[],
        );

        // Then
        assert!(
            rendered.contains("Grep — handled by the `do-everything` subagent"),
            "non-shell tools keep the delegation clause: {rendered}"
        );
        assert!(
            rendered.contains("request_action"),
            "the shell replacement renders the actions surface: {rendered}"
        );
    }

    /// The still-available exec tools (e.g. Read) remain listed as the MUST-use set even when
    /// other tools are replaced — replacement narrows the set, it doesn't remove the preamble's
    /// guidance for what remains.
    #[test]
    fn preamble_with_replaced_tools_still_lists_the_remaining_tools() {
        // When
        let rendered = managed_codebase_preamble(
            &[SubagentReplacement {
                name: "explorer",
                replaced: &["Grep", "Glob"],
            }],
            &[],
        );

        // Then
        assert!(
            rendered.contains("Read") && rendered.contains("Write"),
            "preamble must still list the remaining available tools: {rendered}"
        );
    }

    /// `create_with_subagent` prepends the subagent-aware preamble (not the plain one) to both
    /// CLAUDE.md and AGENTS.md.
    #[test]
    fn create_with_subagent_prepends_the_enforcement_paragraph_to_claude_and_agents_md() {
        // Given
        let source_dir = tempfile::tempdir().unwrap();
        std::fs::write(source_dir.path().join("CLAUDE.md"), "# CLAUDE.md\n").unwrap();
        std::fs::write(source_dir.path().join("AGENTS.md"), "# AGENTS.md\n").unwrap();

        // When
        let ctx = SandboxContextDir::create_with_subagent_on(
            &git_program(),
            &tddy_fs_testing::DiskFs,
            source_dir.path(),
            &[SubagentReplacement {
                name: "explorer",
                replaced: &["Grep", "Glob"],
            }],
            CLAUDE_GLOBS,
            &guidance_files(),
        )
        .expect("create_with_subagent must succeed");

        // Then
        for filename in ["CLAUDE.md", "AGENTS.md"] {
            let content = std::fs::read_to_string(ctx.path().join(filename))
                .unwrap_or_else(|_| panic!("{filename} must exist"));
            assert!(
                content.contains("explorer"),
                "{filename} must mention the replacing subagent: {content}"
            );
        }
    }

    /// `create(source_dir, globs)` is equivalent to `create_with_subagent(source_dir, &[], globs)`.
    #[test]
    fn create_without_subagent_omits_the_enforcement_paragraph() {
        // Given
        let source_dir = tempfile::tempdir().unwrap();
        std::fs::write(source_dir.path().join("CLAUDE.md"), "# CLAUDE.md\n").unwrap();

        // When
        let ctx = SandboxContextDir::create_on(
            &git_program(),
            &tddy_fs_testing::DiskFs,
            source_dir.path(),
            CLAUDE_GLOBS,
            &guidance_files(),
        )
        .expect("create must succeed");
        let claude_md = std::fs::read_to_string(ctx.path().join("CLAUDE.md")).unwrap();

        // Then
        assert!(
            !claude_md.contains("not available") && !claude_md.contains("NOT available"),
            "plain create() must not include a tool-replacement paragraph: {claude_md}"
        );
    }

    #[test]
    fn sandbox_context_dir_copies_only_allow_listed_paths_not_the_full_repo() {
        // Given — repo layout with node_modules symlink that breaks naive fs::copy
        let source_dir = tempfile::tempdir().unwrap();
        std::fs::write(source_dir.path().join("CLAUDE.md"), "# project\n").unwrap();
        std::fs::write(source_dir.path().join("secret.rs"), "fn main() {}").unwrap();
        std::fs::create_dir_all(source_dir.path().join("node_modules/.bin")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink(
            "../../../secret.rs",
            source_dir.path().join("node_modules/.bin/secret"),
        )
        .unwrap();

        // When
        let ctx = SandboxContextDir::create_on(
            &git_program(),
            &tddy_fs_testing::DiskFs,
            source_dir.path(),
            CLAUDE_GLOBS,
            &guidance_files(),
        )
        .expect("create must succeed");

        // Then — guidance copied, codebase and node_modules omitted
        assert!(ctx.path().join("CLAUDE.md").exists());
        assert!(!ctx.path().join("secret.rs").exists());
        assert!(!ctx.path().join("node_modules").exists());
    }

    #[test]
    fn copy_tree_follows_symlink_to_directory_within_repo() {
        // Given
        let root = tempfile::tempdir().unwrap();
        let real_dir = root.path().join("real-skills");
        std::fs::create_dir_all(real_dir.join("nested")).unwrap();
        std::fs::write(real_dir.join("nested/skill.md"), "skill").unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("real-skills", root.path().join("skills")).unwrap();
        #[cfg(not(unix))]
        return;

        let dest = tempfile::tempdir().unwrap();
        let mut visited = HashSet::new();

        // When
        copy_tree_within_root_on(
            &tddy_fs_testing::DiskFs,
            &root.path().join("skills"),
            &dest.path().join("skills"),
            root.path(),
            &mut visited,
        )
        .expect("copy_tree_within_root");

        // Then
        let copied = std::fs::read_to_string(dest.path().join("skills/nested/skill.md")).unwrap();
        assert_eq!(copied, "skill");
    }

    #[test]
    fn copy_context_skips_symlink_outside_repo() {
        // Given
        let source_dir = tempfile::tempdir().unwrap();
        std::fs::write(source_dir.path().join("CLAUDE.md"), "# ok\n").unwrap();
        std::fs::create_dir_all(source_dir.path().join(".claude")).unwrap();
        #[cfg(unix)]
        std::os::unix::fs::symlink("/etc/passwd", source_dir.path().join(".claude/leak")).unwrap();
        #[cfg(not(unix))]
        return;

        // When
        let ctx = SandboxContextDir::create_on(
            &git_program(),
            &tddy_fs_testing::DiskFs,
            source_dir.path(),
            CLAUDE_GLOBS,
            &guidance_files(),
        )
        .expect("create must succeed");

        // Then
        assert!(!ctx.path().join(".claude/leak").exists());
    }

    #[test]
    fn sandbox_spec_rejects_empty_command() {
        // Given
        let spec = SandboxSpec {
            project_root: "/tmp/project".into(),
            scratch_dir: "/tmp/project/.work".into(),
            egress_dir: "/tmp/project/out".into(),
            allow_read_paths: vec![],
            command: vec![],
            env: Default::default(),
            profile_path: "/tmp/project/profile.sb".into(),
            loopback_allow_ports: vec![],
            ipc_socket: None,
            cwd: None,
        };

        // When / Then
        assert!(spec.validate().is_err());
    }
}
