//! The port a session start cuts its worktree on this host through (`#bazel-rust-2` 16/19).
//!
//! A start's worktree step is one call: resolve the integration base, fetch it, and add the
//! worktree the session's changeset asks for ([`setup_worktree_for_session_with_optional_chain_base_and_ssh_env`]).
//! The start lifecycle around it — the step it reports, a cancel or deadline that lands while it
//! runs, the undo of what it made — is the daemon's own logic, and a test of that logic needs the
//! cut to take as long as the test says, not as long as git does. [`WorktreeCut`] is that seam:
//! production cuts with git ([`GitWorktreeCut`]); a test wraps it to hold the cut open.
//!
//! A start whose OS user is under a supervisor cuts in the supervisor's shell instead, which is
//! not this port.
//!
//! [`setup_worktree_for_session_with_optional_chain_base_and_ssh_env`]: crate::worktree::setup_worktree_for_session_with_optional_chain_base_and_ssh_env

use std::path::{Path, PathBuf};

use crate::worktree::{setup_worktree_for_session_with_optional_chain_base_and_ssh_env, GitRemoteSshEnv};

/// What a start asks its worktree cut for.
#[derive(Debug, Clone, Copy)]
pub struct WorktreeCutRequest<'a> {
    /// The project's repository the worktree is cut from.
    pub repo_root: &'a Path,
    /// The session's directory, whose changeset names the branch intent and the worktree.
    pub session_dir: &'a Path,
    /// The chain base the start selected, when it selected one.
    pub chain_base_ref: Option<&'a str>,
    /// The ssh environment the cut's fetch runs with.
    pub ssh_env: &'a GitRemoteSshEnv,
}

/// Cuts a session's worktree on this host. Blocking: called off the async runtime.
pub trait WorktreeCut: Send + Sync {
    /// Cut the worktree `request` asks for and record it in the session's changeset; the path of
    /// the worktree the session runs in.
    fn cut(&self, request: &WorktreeCutRequest<'_>) -> Result<PathBuf, String>;
}

/// The production cut: git, through `tddy-git-exec`.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitWorktreeCut;

impl WorktreeCut for GitWorktreeCut {
    fn cut(&self, request: &WorktreeCutRequest<'_>) -> Result<PathBuf, String> {
        setup_worktree_for_session_with_optional_chain_base_and_ssh_env(
            request.repo_root,
            request.session_dir,
            request.chain_base_ref,
            request.ssh_env,
        )
    }
}
