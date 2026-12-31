//! The values of home worktrees and of the base a worktree was cut from.

use std::fmt;
use std::path::{Path, PathBuf};

/// Why a home worktree could not be created or brought current.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HomeWorktreeError {
    /// `main_branch_ref` does not resolve in the main repository after fetching it.
    UnknownRef(String),
    /// A path exists where the home worktree belongs, and it is not that worktree.
    PathTaken(PathBuf),
    /// A git command failed; the message is git's.
    Git(String),
}

impl fmt::Display for HomeWorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::UnknownRef(r) => write!(f, "main branch ref {r} does not resolve"),
            Self::PathTaken(p) => write!(f, "{} exists and is not the home worktree", p.display()),
            Self::Git(msg) => write!(f, "git failed: {msg}"),
        }
    }
}

impl std::error::Error for HomeWorktreeError {}

/// What a session's own home worktree is cut from, and where it goes.
#[derive(Debug, Clone, Copy)]
pub struct HomeWorktreeCut<'a> {
    pub main_repo: &'a Path,
    pub worktrees_root: &'a Path,
    pub project_id: &'a str,
    pub session_id: &'a str,
    pub main_branch_ref: &'a str,
}

/// The home worktree's path for `project_id` under `worktrees_root`.
pub fn home_worktree_path(worktrees_root: &Path, project_id: &str) -> PathBuf {
    worktrees_root.join(project_id).join("home")
}

/// The home worktree the session `session_id` of `project_id` works in, under `worktrees_root`:
/// one detached checkout per project-home or orchestrator session, so no session's removal can
/// take another's checkout with it.
pub fn session_home_worktree_path(
    worktrees_root: &Path,
    project_id: &str,
    session_id: &str,
) -> PathBuf {
    worktrees_root
        .join(project_id)
        .join("homes")
        .join(session_id)
}

/// The area under `worktrees_root` that holds every session's own home worktree of `project_id`.
pub fn session_home_worktrees_root(worktrees_root: &Path, project_id: &str) -> PathBuf {
    worktrees_root.join(project_id).join("homes")
}

/// Where a home worktree stands against its trunk's remote tip, just fetched.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize)]
pub struct BaseFreshness {
    /// The trunk ref compared against (`origin/master`).
    pub trunk_ref: String,
    /// The home worktree's `HEAD`.
    pub home_commit: String,
    /// The trunk ref's commit after the fetch.
    pub remote_tip: String,
    /// Commits the home has that the tip does not.
    pub ahead: u32,
    /// Commits the tip has that the home does not.
    pub behind: u32,
    pub fetched_at_unix_ms: u64,
}

/// Why a home worktree was not brought to its trunk's tip.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RefreshRefusal {
    /// The home has commits the tip does not: a fast-forward cannot reach the tip.
    Diverged(BaseFreshness),
    /// A git command failed; the message is git's.
    Git(String),
}

impl fmt::Display for RefreshRefusal {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Diverged(at) => write!(
                f,
                "the home worktree has {} commit(s) {} does not; it is only ever fast-forwarded, so it was left at {}",
                at.ahead, at.trunk_ref, at.home_commit
            ),
            Self::Git(message) => write!(f, "git failed: {message}"),
        }
    }
}

/// The commit a session's worktree was cut from, and how far it was behind its remote tip.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct CutBase {
    pub commit: String,
    pub behind: u32,
}

/// The git invocations that read a worktree's [`CutBase`]: its `HEAD`, then the commits its
/// upstream has that it does not. Shared by the local cut (run here) and the remote cut (run
/// through the target's shell), so both report the same thing.
pub const CUT_BASE_COMMIT_ARGS: [&str; 2] = ["rev-parse", "HEAD"];
pub const CUT_BASE_BEHIND_ARGS: [&str; 3] = ["rev-list", "--count", "HEAD..@{upstream}"];
