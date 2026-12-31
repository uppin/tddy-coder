//! [`GitHostWorktrees`]: the session host's worktree ports over this crate's operations. Each method
//! calls the function of the same name with the same arguments.

use std::ffi::OsStr;
use std::path::Path;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tddy_daemon_extensions::WorktreeSnapshot;
use tddy_git_exec_contract::GitProgram;
use tddy_remote_shell_api::api::RemoteShell;
use tddy_rpc::Status;
use tddy_worktree_service_api::api::host_worktrees::{
    BoundedGit, HostWorktrees, LocalWorktreeRemoval, RoomGit, TargetWorktreeRemoval,
    WorktreeLossReads, WorktreeMeasurement,
};
use tddy_worktree_service_api::api::session_worktree_removal::{
    SessionWorktreeRemoval, WorktreeRemovalOutcome,
};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::files::{WorktreeEntry, WorktreeFileContent};
use tddy_worktree_service_rules::loss::{WorktreeLoss, WorktreeSyncError};
use tddy_worktree_service_rules::removal::RemoveWorktreeError;

use crate::{
    bazel_cache, target_worktrees, worktree_files, worktree_loss, worktree_measurement, worktrees,
};

/// The worktree operations of a daemon, on this host and on a session's target.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitHostWorktrees;

impl HostWorktrees for GitHostWorktrees {}

impl WorktreeFiles for GitHostWorktrees {
    fn listed_files(&self, git: &GitProgram, worktree_root: &Path) -> Result<Vec<String>, Status> {
        worktree_files::git_listed_files(git, worktree_root)
    }

    fn directory_entries(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        worktree_root: &Path,
        rel_path: &str,
    ) -> Result<Vec<WorktreeEntry>, Status> {
        worktree_files::list_worktree_directory_entries_on(git, fs, worktree_root, rel_path)
    }

    fn read_utf8(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        worktree_root: &Path,
        rel_path: &str,
    ) -> Result<WorktreeFileContent, Status> {
        worktree_files::read_worktree_file_utf8_on(git, fs, worktree_root, rel_path)
    }
}

#[async_trait]
impl SessionWorktreeRemoval for GitHostWorktrees {
    async fn remove_session_worktree(
        &self,
        shell: &dyn RemoteShell,
        repo: Option<&str>,
        worktree: &str,
        allow_rm_fallback: bool,
    ) -> Result<WorktreeRemovalOutcome, String> {
        target_worktrees::remove_session_worktree_via_shell(
            shell,
            repo,
            worktree,
            allow_rm_fallback,
        )
        .await
    }

    async fn prune_worktree_registration(
        &self,
        shell: &dyn RemoteShell,
        repo: &str,
    ) -> Result<(), String> {
        target_worktrees::prune_worktree_registration_via_shell(shell, repo).await
    }
}

impl LocalWorktreeRemoval for GitHostWorktrees {
    fn remove_worktree_under_repo(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), RemoveWorktreeError> {
        worktrees::remove_worktree_under_repo(git, repo_root, worktree_path)
    }

    fn force_remove_worktree_under_repo(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), RemoveWorktreeError> {
        worktrees::force_remove_worktree_under_repo(git, fs, repo_root, worktree_path)
    }

    fn release_bazel_cache_on_this_host(&self, worktree: &Path) {
        bazel_cache::release_on_this_host(worktree);
    }
}

#[async_trait]
impl TargetWorktreeRemoval for GitHostWorktrees {
    async fn target_path_is_present(
        &self,
        shell: &dyn RemoteShell,
        path: &str,
    ) -> Result<bool, Status> {
        target_worktrees::target_path_is_present(shell, path).await
    }

    async fn force_remove_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo: &str,
        worktree: &str,
    ) -> Result<(), Status> {
        target_worktrees::force_remove_worktree_via_shell(shell, repo, worktree).await
    }

    async fn remove_target_worktree(
        &self,
        shell: &dyn RemoteShell,
        worktree: &str,
    ) -> Result<(), Status> {
        target_worktrees::remove_target_worktree(shell, worktree).await
    }
}

#[async_trait]
impl WorktreeLossReads for GitHostWorktrees {
    fn read_local_worktree_loss(
        &self,
        git: &GitProgram,
        worktree: &Path,
        base: Option<&str>,
    ) -> Result<WorktreeLoss, WorktreeSyncError> {
        worktree_loss::read_local_worktree_loss(git, worktree, base)
    }

    async fn read_target_worktree_loss(
        &self,
        shell: &dyn RemoteShell,
        worktree: &str,
        base: Option<&str>,
    ) -> Result<WorktreeLoss, Status> {
        worktree_loss::read_target_worktree_loss(shell, worktree, base).await
    }
}

impl WorktreeMeasurement for GitHostWorktrees {
    fn snapshot_worktree_within(
        &self,
        git: &GitProgram,
        worktree_root: &Path,
        budget: Duration,
    ) -> WorktreeSnapshot {
        worktree_measurement::snapshot_worktree_within(git, worktree_root, budget)
    }
}

impl BoundedGit for GitHostWorktrees {
    fn output(
        &self,
        git: &GitProgram,
        root: &Path,
        args: &[&str],
        envs: &[(&str, &OsStr)],
        deadline: Instant,
    ) -> Result<Vec<u8>, String> {
        worktree_measurement::git_output(git, root, args, envs, deadline)
    }

    fn stdout(&self, git: &GitProgram, root: &Path, args: &[&str], deadline: Instant) -> String {
        worktree_measurement::git_stdout(git, root, args, deadline)
    }

    fn stdout_with(
        &self,
        git: &GitProgram,
        root: &Path,
        args: &[&str],
        envs: &[(&str, &OsStr)],
        deadline: Instant,
    ) -> String {
        worktree_measurement::git_stdout_with(git, root, args, envs, deadline)
    }
}

impl RoomGit for GitHostWorktrees {}
