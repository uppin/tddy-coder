//! [`GitCli`]: the git ports of a session host, implemented over this crate's free functions.

use std::path::{Path, PathBuf};
use std::process::Output;

use async_trait::async_trait;
use tddy_git_api::api::{
    BaseFreshness, CutBase, GitPlumbing, GitRemoteSshEnv, HomeWorktreeCut, HomeWorktreeError,
    RefreshRefusal, RemoteCheckout, RemoteCheckoutError, RemoteWorktreeRequest, TargetCheckouts,
    UserShellGit, WorktreeInfo,
};
use tddy_git_exec_contract::GitProgram;
use tddy_remote_shell_api::api::RemoteShell;

use crate::{as_user_branches, as_user_worktree};

/// The `git` command line as a session host's git: a unit struct, since the free functions it calls
/// keep no state of their own.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitCli;

#[async_trait]
impl UserShellGit for GitCli {
    async fn detect_default_remote_name_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<Option<String>, String> {
        as_user_branches::detect_default_remote_name_via_shell(shell, repo_root).await
    }

    async fn list_recent_remote_branches_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        remote: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        as_user_branches::list_recent_remote_branches_via_shell(shell, repo_root, remote, limit)
            .await
    }

    async fn canonicalize_dir_via_shell(
        &self,
        shell: &dyn RemoteShell,
        path: &Path,
    ) -> Result<PathBuf, String> {
        as_user_branches::canonicalize_dir_via_shell(shell, path).await
    }

    async fn check_repo_dir_exists(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<bool, String> {
        as_user_worktree::check_repo_dir_exists(shell, repo_root).await
    }

    async fn resolve_default_base_ref_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<String, String> {
        as_user_worktree::resolve_default_base_ref_via_shell(shell, repo_root).await
    }

    async fn fetch_ref_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        ref_spec: &str,
    ) -> Result<(), String> {
        as_user_worktree::fetch_ref_via_shell(shell, repo_root, ref_spec).await
    }

    async fn find_existing_worktree_for_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        branch: &str,
    ) -> Result<Option<PathBuf>, String> {
        as_user_worktree::find_existing_worktree_for_branch_via_shell(shell, repo_root, branch)
            .await
    }

    async fn create_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        worktree_name: &str,
        branch: &str,
        base_ref: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        as_user_worktree::create_worktree_via_shell(
            shell,
            repo_root,
            worktree_name,
            branch,
            base_ref,
        )
        .await
    }

    async fn add_worktree_for_existing_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        worktree_name: &str,
        branch: &str,
    ) -> Result<PathBuf, String> {
        as_user_worktree::add_worktree_for_existing_branch_via_shell(
            shell,
            repo_root,
            worktree_name,
            branch,
        )
        .await
    }

    async fn ensure_home_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        project_id: &str,
        session_id: &str,
        trunk_ref: &str,
    ) -> Result<PathBuf, String> {
        as_user_worktree::ensure_home_worktree_via_shell(
            shell, repo_root, project_id, session_id, trunk_ref,
        )
        .await
    }

    async fn push_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        worktree_path: &Path,
        remote: &str,
        branch: &str,
    ) -> Result<(), String> {
        as_user_worktree::push_branch_via_shell(shell, worktree_path, remote, branch).await
    }

    async fn read_worktree_head_and_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        worktree_path: &Path,
    ) -> Result<(String, String), String> {
        as_user_worktree::read_worktree_head_and_branch_via_shell(shell, worktree_path).await
    }
}

#[async_trait]
impl TargetCheckouts for GitCli {
    async fn setup_remote_worktree(
        &self,
        shell: &dyn RemoteShell,
        request: &RemoteWorktreeRequest,
    ) -> Result<RemoteCheckout, RemoteCheckoutError> {
        crate::setup_remote_worktree(shell, request).await
    }
}

impl GitPlumbing for GitCli {
    fn detect_default_remote_name(&self, git: &GitProgram, repo_root: &Path) -> Option<String> {
        crate::detect_default_remote_name(git, repo_root)
    }

    fn worktree_path_for_branch(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> Option<PathBuf> {
        crate::worktree_path_for_branch(git, repo_root, branch)
    }

    fn checked_out_branch_name(
        &self,
        git: &GitProgram,
        worktree_dir: &Path,
    ) -> Result<Option<String>, String> {
        crate::checked_out_branch_name(git, worktree_dir)
    }

    fn run_remote_git(
        &self,
        git: &GitProgram,
        dir: &Path,
        args: &[&str],
        what: &str,
    ) -> Result<Output, String> {
        let mut command = crate::remote_git_command(git, dir, &crate::GitRemoteSshEnv::ambient())?;
        command.args(args);
        crate::run_bounded_remote_git(command, what)
    }

    fn count_divergence(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        base_sha: &str,
        head_sha: &str,
    ) -> Result<(u32, u32), String> {
        crate::count_divergence(git, repo_root, base_sha, head_sha)
    }

    fn fetch_chain_pr_integration_base_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        crate::fetch_chain_pr_integration_base_with_ssh_env(
            git,
            repo_root,
            integration_base_ref,
            ssh_env,
        )
    }

    fn fetch_integration_base(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
    ) -> Result<(), String> {
        crate::fetch_integration_base(git, repo_root, integration_base_ref)
    }

    fn fetch_integration_base_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        crate::fetch_integration_base_with_ssh_env(git, repo_root, integration_base_ref, ssh_env)
    }

    fn fetch_origin_master_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        crate::fetch_origin_master_with_ssh_env(git, repo_root, ssh_env)
    }

    fn fetch_ref_for_workflow_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        start_ref: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        crate::fetch_ref_for_workflow_with_ssh_env(git, repo_root, start_ref, ssh_env)
    }

    fn fetch_selected_branch_before_checkout_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        branch: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        crate::fetch_selected_branch_before_checkout_with_ssh_env(
            git,
            repo_root,
            integration_base_ref,
            branch,
            ssh_env,
        )
    }

    fn resolve_default_integration_base_ref(
        &self,
        git: &GitProgram,
        repo_root: &Path,
    ) -> Result<String, String> {
        crate::resolve_default_integration_base_ref(git, repo_root)
    }

    fn resolve_default_integration_base_ref_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String> {
        crate::resolve_default_integration_base_ref_with_ssh_env(git, repo_root, ssh_env)
    }

    fn resolve_default_integration_base_ref_with_remote(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        preferred_remote: Option<&str>,
    ) -> Result<String, String> {
        crate::resolve_default_integration_base_ref_with_remote(git, repo_root, preferred_remote)
    }

    fn resolve_default_integration_base_ref_with_remote_and_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        preferred_remote: Option<&str>,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String> {
        crate::resolve_default_integration_base_ref_with_remote_and_ssh_env(
            git,
            repo_root,
            preferred_remote,
            ssh_env,
        )
    }

    fn first_free_suffixed_branch_name(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> String {
        crate::first_free_suffixed_branch_name(git, repo_root, branch)
    }

    fn remote_branch_ref_sha(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> Option<String> {
        crate::remote_branch_ref_sha(git, repo_root, branch)
    }

    fn list_recent_remote_branches(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        remote: &str,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        crate::list_recent_remote_branches(git, repo_root, remote, limit)
    }

    fn list_recent_remote_branches_skip(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        remote: &str,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<String>, String> {
        crate::list_recent_remote_branches_skip(git, repo_root, remote, skip, limit)
    }

    fn push_new_branch_to_remote_with_ssh_env(
        &self,
        git: &GitProgram,
        worktree_dir: &Path,
        branch: &str,
        remote: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String> {
        crate::push_new_branch_to_remote_with_ssh_env(git, worktree_dir, branch, remote, ssh_env)
    }

    fn create_worktree_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
        start_point: Option<&str>,
    ) -> Result<PathBuf, String> {
        crate::create_worktree_on(git, fs, repo_root, name, branch, start_point)
    }

    fn create_worktree_with_retry(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
        start_point: Option<&str>,
    ) -> Result<(PathBuf, String), String> {
        crate::create_worktree_with_retry(git, fs, repo_root, name, branch, start_point)
    }

    fn add_worktree_for_existing_branch_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
    ) -> Result<PathBuf, String> {
        crate::add_worktree_for_existing_branch_on(git, fs, repo_root, name, branch)
    }

    fn try_find_existing_worktree_for_branch_ref(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch_ref: &str,
    ) -> Result<Option<PathBuf>, String> {
        crate::try_find_existing_worktree_for_branch_ref(git, repo_root, branch_ref)
    }

    fn remove_worktree_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), String> {
        crate::remove_worktree_on(git, fs, repo_root, worktree_path)
    }

    fn list_worktrees(
        &self,
        git: &GitProgram,
        repo_root: &Path,
    ) -> Result<Vec<WorktreeInfo>, String> {
        crate::list_worktrees(git, repo_root)
    }

    fn ensure_session_home_worktree(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        cut: HomeWorktreeCut<'_>,
    ) -> Result<PathBuf, HomeWorktreeError> {
        crate::ensure_session_home_worktree(
            git,
            fs,
            cut.main_repo,
            cut.worktrees_root,
            cut.project_id,
            cut.session_id,
            cut.main_branch_ref,
        )
    }

    fn fast_forward_home_worktree(
        &self,
        git: &GitProgram,
        home: &Path,
        main_branch_ref: &str,
    ) -> Result<(), HomeWorktreeError> {
        crate::fast_forward_home_worktree(git, home, main_branch_ref)
    }

    fn cut_base(&self, git: &GitProgram, worktree: &Path) -> Result<CutBase, String> {
        crate::cut_base_of_worktree(git, worktree)
    }

    fn branch_of_worktree(&self, git: &GitProgram, worktree: &Path) -> Result<String, String> {
        crate::branch_of_worktree(git, worktree)
    }

    fn base_freshness(
        &self,
        git: &GitProgram,
        home: &Path,
        trunk_ref: &str,
    ) -> Result<BaseFreshness, String> {
        crate::base_freshness(git, home, trunk_ref)
    }

    fn refresh_home(
        &self,
        git: &GitProgram,
        home: &Path,
        trunk_ref: &str,
    ) -> Result<BaseFreshness, RefreshRefusal> {
        crate::refresh_home(git, home, trunk_ref)
    }
}
