//! What a session's record says about an agent run in tmux on a target.

use super::*;

/// Whether the session in `session_dir` ran its agent in tmux on a target: its record names
/// both a tmux session and a target. Its agent is ended on that target, never by a local task.
pub(super) fn is_target_tmux_run(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> bool {
    read_session_metadata_on(fs, session_dir)
        .map(|metadata| metadata.tmux_session.is_some() && metadata.target.is_some())
        .unwrap_or(false)
}

/// Whether the session in `session_dir` ran its agent in tmux on a target and was closed since: its
/// `worktree-removed` marker says the close ended and checked that tmux session.
pub(super) fn closed_on_its_target(fs: &dyn tddy_fs_contract::Fs, session_dir: &Path) -> bool {
    target_tmux_run_of(fs, session_dir).is_some() && worktree_removal_recorded_on(fs, session_dir)
}

pub(super) fn target_tmux_run_of(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Option<tddy_core::SessionTarget> {
    let metadata = read_session_metadata_on(fs, session_dir).ok()?;
    metadata.tmux_session?;
    metadata.target
}

/// What a delete removes on a session's target, read from its record before the record goes: the
/// target and the worktree there. `None` for a session whose agent ran here, and for one whose
/// worktrees a close already removed (its `worktree-removed` marker): nothing is left there, and a
/// target that can no longer be reached must not keep the record from going.
pub(crate) fn target_worktree_of(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
) -> Option<(tddy_core::SessionTarget, String)> {
    if worktree_removal_recorded_on(fs, session_dir) {
        return None;
    }
    let metadata = read_session_metadata_on(fs, session_dir).ok()?;
    Some((metadata.target?, metadata.repo_path?))
}
