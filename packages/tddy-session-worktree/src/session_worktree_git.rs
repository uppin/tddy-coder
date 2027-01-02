//! [`SessionWorktreeGit`] over this host's filesystem: each method is this crate's function of the
//! same work.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;
use tddy_session_worktree_api::api::base_sync::{BaseSyncRefs, BranchBaseSync};
use tddy_session_worktree_api::api::session_worktree_git::{
    ChainBaseQuestion, RestoredWorktree, SessionWorktreeGit,
};

/// The git work on session worktrees, reading their records through `fs`.
pub struct HostSessionWorktreeGit {
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

#[async_trait]
impl SessionWorktreeGit for HostSessionWorktreeGit {
    fn base_sync_refs(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        repo_root: &Path,
        branch: &str,
        base_branch: &str,
    ) -> Result<BaseSyncRefs, String> {
        crate::base_sync::resolve_base_sync_refs(git, plumbing, repo_root, branch, base_branch)
    }

    fn compare_base_sync(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        repo_root: &Path,
        refs: &BaseSyncRefs,
    ) -> Result<BranchBaseSync, String> {
        crate::base_sync::compare_base_sync_refs(git, plumbing, repo_root, refs)
    }

    async fn chain_base(
        &self,
        git: GitProgram,
        plumbing: Arc<dyn GitPlumbing>,
        asked: ChainBaseQuestion<'_>,
    ) -> Result<Option<String>, String> {
        crate::resolve_chain_base_ref_off_worker(
            git,
            plumbing,
            Arc::clone(&self.fs),
            asked.sessions_base,
            asked.work_queue_parent,
            asked.spawned,
        )
        .await
    }

    fn restore_worktree(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        restored: RestoredWorktree<'_>,
    ) -> Result<PathBuf, String> {
        let RestoredWorktree {
            session_dir,
            main_repo,
            ssh_env,
        } = restored;
        crate::worktree::resolve_persisted_worktree_integration_base_for_session_with_ssh_env(
            git,
            plumbing,
            self.fs.as_ref(),
            session_dir,
            main_repo,
            ssh_env,
        )
        .and_then(|base_ref| {
            crate::worktree::setup_worktree_for_session_with_integration_base_and_ssh_env(
                git,
                plumbing,
                self.fs.as_ref(),
                main_repo,
                session_dir,
                &base_ref,
                ssh_env,
            )
        })
    }
}
