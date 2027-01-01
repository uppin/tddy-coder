//! Setting up a session's worktree and resolving the bases it is cut from, as a port.
//! `tddy-session-worktree` implements it over git.

use std::path::{Path, PathBuf};

use tddy_session_store_api::api::error::WorkflowError;

/// The parent session a child is chained onto: the sessions tree that holds it, and its id.
#[derive(Debug, Clone, Copy)]
pub struct ChainParent<'a> {
    pub sessions_root: &'a Path,
    pub parent_session_id: &'a str,
}

/// The session-worktree operations a caller outside `tddy-session-worktree` asks for.
pub trait SessionWorktrees: Send + Sync {
    /// The integration base resume and follow-up worktree operations must use for this session.
    fn persisted_integration_base(
        &self,
        session_dir: &Path,
        repo_root: &Path,
    ) -> Result<String, String>;

    /// Create the session's worktree from `integration_base_ref`.
    fn set_up_with_integration_base(
        &self,
        repo_root: &Path,
        session_dir: &Path,
        integration_base_ref: &str,
    ) -> Result<PathBuf, String>;

    /// `<remote>/<parent-branch>`, from the parent session's persisted changeset.
    fn chain_base_of_parent(
        &self,
        parent: ChainParent<'_>,
        child_project_repo: &Path,
    ) -> Result<String, WorkflowError>;

    /// Set up the child's worktree on the resolved chain base.
    fn integrate_chain_base(
        &self,
        parent: ChainParent<'_>,
        child_session_dir: &Path,
        child_project_repo: &Path,
        resolved_origin_ref: &str,
    ) -> Result<(), WorkflowError>;
}

/// Sets up the worktree of one session, for a caller that needs no more of its worktrees.
pub trait SessionWorktreeSetup: std::fmt::Debug + Send + Sync {
    /// Create the session's worktree, or reuse the one it has, from `optional_chain_base_ref`, or
    /// from the repository's default integration base when there is none.
    fn set_up_with_optional_chain_base(
        &self,
        repo_root: &Path,
        session_dir: &Path,
        optional_chain_base_ref: Option<&str>,
    ) -> Result<PathBuf, String>;
}
