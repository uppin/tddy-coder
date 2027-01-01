//! [`SessionWorktrees`] over the host's git: each method is the free function this crate already
//! offers for it.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

use crate::api::session_worktrees::{ChainParent, SessionWorktreeSetup, SessionWorktrees};
use crate::WorkflowError;

/// A [`SessionWorktreeSetup`] that runs `git` through `plumbing` over `fs`.
pub fn git_session_worktree_setup(
    git: GitProgram,
    plumbing: Arc<dyn GitPlumbing>,
    fs: Arc<dyn tddy_fs_contract::Fs>,
) -> Arc<dyn SessionWorktreeSetup> {
    Arc::new(GitSessionWorktrees { git, plumbing, fs })
}

impl SessionWorktreeSetup for GitSessionWorktrees {
    fn set_up_with_optional_chain_base(
        &self,
        repo_root: &Path,
        session_dir: &Path,
        optional_chain_base_ref: Option<&str>,
    ) -> Result<PathBuf, String> {
        crate::setup_worktree_for_session_with_optional_chain_base(
            &self.git,
            self.plumbing.as_ref(),
            self.fs.as_ref(),
            repo_root,
            session_dir,
            optional_chain_base_ref,
        )
    }
}

/// The session worktrees of the repositories on this host, worked through `git`.
#[derive(Debug)]
pub struct GitSessionWorktrees {
    pub git: GitProgram,
    pub plumbing: Arc<dyn GitPlumbing>,
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionWorktrees for GitSessionWorktrees {
    fn persisted_integration_base(
        &self,
        session_dir: &Path,
        repo_root: &Path,
    ) -> Result<String, String> {
        crate::resolve_persisted_worktree_integration_base_for_session(
            &self.git,
            self.plumbing.as_ref(),
            self.fs.as_ref(),
            session_dir,
            repo_root,
        )
    }

    fn set_up_with_integration_base(
        &self,
        repo_root: &Path,
        session_dir: &Path,
        integration_base_ref: &str,
    ) -> Result<PathBuf, String> {
        crate::setup_worktree_for_session_with_integration_base(
            &self.git,
            self.plumbing.as_ref(),
            self.fs.as_ref(),
            repo_root,
            session_dir,
            integration_base_ref,
        )
    }

    fn chain_base_of_parent(
        &self,
        parent: ChainParent<'_>,
        child_project_repo: &Path,
    ) -> Result<String, WorkflowError> {
        crate::resolve_chain_integration_base_ref_from_parent_session_on(
            &self.git,
            self.plumbing.as_ref(),
            self.fs.as_ref(),
            parent.sessions_root,
            parent.parent_session_id,
            child_project_repo,
        )
    }

    fn integrate_chain_base(
        &self,
        parent: ChainParent<'_>,
        child_session_dir: &Path,
        child_project_repo: &Path,
        resolved_origin_ref: &str,
    ) -> Result<(), WorkflowError> {
        crate::integrate_chain_base_into_session_worktree_bootstrap(
            &self.git,
            self.plumbing.as_ref(),
            self.fs.as_ref(),
            parent,
            child_session_dir,
            child_project_repo,
            resolved_origin_ref,
        )
    }
}
