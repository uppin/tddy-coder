//! The git work on session worktrees that a caller asks for, without naming the crate that does it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_git_api::api::{GitPlumbing, GitRemoteSshEnv};
use tddy_git_exec_contract::GitProgram;

use super::base_sync::{BaseSyncRefs, BranchBaseSync};

/// The branch a session is being spawned on: the repository, the work item, and the new branch's name.
#[derive(Debug, Clone, Copy)]
pub struct SpawnedBranch<'a> {
    pub repo_root: &'a Path,
    pub work_item_id: &'a str,
    pub new_branch_name: &'a str,
}

/// The parent a spawned branch's base is resolved from.
pub struct ChainBaseQuestion<'a> {
    pub sessions_base: PathBuf,
    pub work_queue_parent: Option<String>,
    pub spawned: SpawnedBranch<'a>,
}

/// The session whose worktree is made again, and the ssh environment its fetches run with.
pub struct RestoredWorktree<'a> {
    pub session_dir: &'a Path,
    pub main_repo: &'a Path,
    pub ssh_env: &'a GitRemoteSshEnv,
}

/// The git work on session worktrees a caller asks for with the git it holds.
#[async_trait]
pub trait SessionWorktreeGit: Send + Sync {
    /// Resolve both sides of the comparison to a ref name and a commit.
    fn base_sync_refs(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        repo_root: &Path,
        branch: &str,
        base_branch: &str,
    ) -> Result<BaseSyncRefs, String>;

    /// Compare two resolved refs.
    fn compare_base_sync(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        repo_root: &Path,
        refs: &BaseSyncRefs,
    ) -> Result<BranchBaseSync, String>;

    /// The chain base of a spawned branch, resolved on the blocking pool.
    async fn chain_base(
        &self,
        git: GitProgram,
        plumbing: Arc<dyn GitPlumbing>,
        asked: ChainBaseQuestion<'_>,
    ) -> Result<Option<String>, String>;

    /// Make the session's worktree again, from the integration base its record names.
    fn restore_worktree(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        restored: RestoredWorktree<'_>,
    ) -> Result<PathBuf, String>;
}
