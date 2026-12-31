//! The session room's git functions with the daemon's own worktree operations handed to them, as
//! the daemon's wiring hands them to a room registry.

#![allow(dead_code)] // each suite uses its own part of these

use std::path::Path;
use std::time::Duration;

use tddy_daemon_livekit::session_room::{self, ActivityDelta, WorktreeSnapshot};
use tddy_git_exec_contract::GitProgram;
use tddy_worktree_service::host_worktrees::GitHostWorktrees;

pub fn write_wip_tree_within(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    worktree_root: &Path,
    budget: Duration,
) -> String {
    session_room::write_wip_tree_within(&GitHostWorktrees, git, fs, worktree_root, budget)
}

pub fn diff_between(
    git: &GitProgram,
    worktree_root: &Path,
    from: &str,
    to: &str,
    paths: &[String],
) -> Result<Vec<u8>, String> {
    session_room::diff_between(&GitHostWorktrees, git, worktree_root, from, to, paths)
}

pub fn changed_paths_between(
    git: &GitProgram,
    worktree_root: &Path,
    from: &str,
    to: &str,
) -> Result<Vec<String>, String> {
    session_room::changed_paths_between(&GitHostWorktrees, git, worktree_root, from, to)
}

pub fn tick_delta(
    git: &GitProgram,
    worktree_root: &Path,
    prev: &WorktreeSnapshot,
    next: &WorktreeSnapshot,
    seq: u64,
) -> Option<ActivityDelta> {
    session_room::tick_delta(&GitHostWorktrees, git, worktree_root, prev, next, seq)
}

pub fn publish_wip_ref(
    git: &GitProgram,
    worktree_root: &Path,
    session_id: &str,
    head_commit: &str,
    wip_tree: &str,
) -> Result<String, String> {
    session_room::publish_wip_ref(
        &GitHostWorktrees,
        git,
        worktree_root,
        session_id,
        head_commit,
        wip_tree,
    )
}

pub fn delete_wip_ref(
    git: &GitProgram,
    worktree_root: &Path,
    session_id: &str,
) -> Result<(), String> {
    session_room::delete_wip_ref(&GitHostWorktrees, git, worktree_root, session_id)
}
