//! Test doubles of the [`GitPlumbing`] port. [`NoGitPlumbing`] is a plumbing that is never expected
//! to run, for suites whose workflows never reach git (a stub backend's worktree step is skipped
//! before any plumbing call): every method panics, so a suite that starts reaching git fails loudly
//! and must inject a plumbing instead. [`RepoGit`] is that plumbing for a suite that starts a
//! session in a repository of its own; a suite about the cut itself runs the daemon's, from a
//! wiring-tests part.

mod repo_git;
pub use repo_git::{repo_git, RepoGit};

use std::path::{Path, PathBuf};
use std::process::Output;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_git_contract::{
    BaseFreshness, CutBase, GitPlumbing, GitRemoteSshEnv, HomeWorktreeCut, HomeWorktreeError,
    HostGit, RefreshRefusal, RemoteCheckout, RemoteCheckoutError, RemoteWorktreeRequest,
    TargetCheckouts, UserShellGit, WorktreeInfo,
};
use tddy_git_exec_contract::GitProgram;
use tddy_remote_shell_contract::RemoteShell;

/// The git ports of a host no call is expected on: every method panics with the same message.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoGitPlumbing;

/// The shared [`NoGitPlumbing`] as the port value a constructor takes.
pub fn no_git_plumbing() -> Arc<dyn GitPlumbing> {
    Arc::new(NoGitPlumbing)
}

/// The shared [`NoGitPlumbing`] as the git a session host is given.
pub fn no_host_git() -> Arc<dyn HostGit> {
    Arc::new(NoGitPlumbing)
}

#[async_trait]
impl UserShellGit for NoGitPlumbing {
    async fn detect_default_remote_name_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
    ) -> Result<Option<String>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn list_recent_remote_branches_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
        _remote: &str,
        _limit: usize,
    ) -> Result<Vec<String>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn canonicalize_dir_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _path: &Path,
    ) -> Result<PathBuf, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn check_repo_dir_exists(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
    ) -> Result<bool, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn resolve_default_base_ref_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
    ) -> Result<String, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn fetch_ref_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
        _ref_spec: &str,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn find_existing_worktree_for_branch_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
        _branch: &str,
    ) -> Result<Option<PathBuf>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn create_worktree_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
        _worktree_name: &str,
        _branch: &str,
        _base_ref: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn add_worktree_for_existing_branch_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
        _worktree_name: &str,
        _branch: &str,
    ) -> Result<PathBuf, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn ensure_home_worktree_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _repo_root: &Path,
        _project_id: &str,
        _session_id: &str,
        _trunk_ref: &str,
    ) -> Result<PathBuf, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn push_branch_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _worktree_path: &Path,
        _remote: &str,
        _branch: &str,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    async fn read_worktree_head_and_branch_via_shell(
        &self,
        _shell: &dyn RemoteShell,
        _worktree_path: &Path,
    ) -> Result<(String, String), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }
}

#[async_trait]
impl TargetCheckouts for NoGitPlumbing {
    async fn setup_remote_worktree(
        &self,
        _shell: &dyn RemoteShell,
        _request: &RemoteWorktreeRequest,
    ) -> Result<RemoteCheckout, RemoteCheckoutError> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }
}

impl GitPlumbing for NoGitPlumbing {
    fn detect_default_remote_name(&self, _git: &GitProgram, _repo_root: &Path) -> Option<String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn worktree_path_for_branch(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _branch: &str,
    ) -> Option<PathBuf> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn checked_out_branch_name(
        &self,
        _git: &GitProgram,
        _worktree_dir: &Path,
    ) -> Result<Option<String>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn run_remote_git(
        &self,
        _git: &GitProgram,
        _dir: &Path,
        _args: &[&str],
        _what: &str,
    ) -> Result<Output, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn count_divergence(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _base_sha: &str,
        _head_sha: &str,
    ) -> Result<(u32, u32), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fetch_chain_pr_integration_base_with_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _integration_base_ref: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fetch_integration_base(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _integration_base_ref: &str,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fetch_integration_base_with_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _integration_base_ref: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fetch_origin_master_with_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fetch_ref_for_workflow_with_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _start_ref: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fetch_selected_branch_before_checkout_with_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _integration_base_ref: &str,
        _branch: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn resolve_default_integration_base_ref(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
    ) -> Result<String, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn resolve_default_integration_base_ref_with_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn resolve_default_integration_base_ref_with_remote(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _preferred_remote: Option<&str>,
    ) -> Result<String, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn resolve_default_integration_base_ref_with_remote_and_ssh_env(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _preferred_remote: Option<&str>,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn first_free_suffixed_branch_name(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _branch: &str,
    ) -> String {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn remote_branch_ref_sha(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _branch: &str,
    ) -> Option<String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn list_recent_remote_branches(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _remote: &str,
        _limit: usize,
    ) -> Result<Vec<String>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn list_recent_remote_branches_skip(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _remote: &str,
        _skip: usize,
        _limit: usize,
    ) -> Result<Vec<String>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn push_new_branch_to_remote_with_ssh_env(
        &self,
        _git: &GitProgram,
        _worktree_dir: &Path,
        _branch: &str,
        _remote: &str,
        _ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn create_worktree_on(
        &self,
        _git: &GitProgram,
        _fs: &dyn tddy_fs_contract::Fs,
        _repo_root: &Path,
        _name: &str,
        _branch: &str,
        _start_point: Option<&str>,
    ) -> Result<PathBuf, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn create_worktree_with_retry(
        &self,
        _git: &GitProgram,
        _fs: &dyn tddy_fs_contract::Fs,
        _repo_root: &Path,
        _name: &str,
        _branch: &str,
        _start_point: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn add_worktree_for_existing_branch_on(
        &self,
        _git: &GitProgram,
        _fs: &dyn tddy_fs_contract::Fs,
        _repo_root: &Path,
        _name: &str,
        _branch: &str,
    ) -> Result<PathBuf, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn try_find_existing_worktree_for_branch_ref(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
        _branch_ref: &str,
    ) -> Result<Option<PathBuf>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn remove_worktree_on(
        &self,
        _git: &GitProgram,
        _fs: &dyn tddy_fs_contract::Fs,
        _repo_root: &Path,
        _worktree_path: &Path,
    ) -> Result<(), String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn list_worktrees(
        &self,
        _git: &GitProgram,
        _repo_root: &Path,
    ) -> Result<Vec<WorktreeInfo>, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn ensure_session_home_worktree(
        &self,
        _git: &GitProgram,
        _fs: &dyn tddy_fs_contract::Fs,
        _cut: HomeWorktreeCut<'_>,
    ) -> Result<PathBuf, HomeWorktreeError> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn fast_forward_home_worktree(
        &self,
        _git: &GitProgram,
        _home: &Path,
        _main_branch_ref: &str,
    ) -> Result<(), HomeWorktreeError> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn cut_base(&self, _git: &GitProgram, _worktree: &Path) -> Result<CutBase, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn branch_of_worktree(&self, _git: &GitProgram, _worktree: &Path) -> Result<String, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn base_freshness(
        &self,
        _git: &GitProgram,
        _home: &Path,
        _trunk_ref: &str,
    ) -> Result<BaseFreshness, String> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }

    fn refresh_home(
        &self,
        _git: &GitProgram,
        _home: &Path,
        _trunk_ref: &str,
    ) -> Result<BaseFreshness, RefreshRefusal> {
        unimplemented!("NoGitPlumbing: no git call expected")
    }
}
