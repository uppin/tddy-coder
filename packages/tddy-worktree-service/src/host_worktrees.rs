//! [`GitHostWorktrees`]: the session host's worktree ports over this crate's operations. Each method
//! calls the function of the same name with the same arguments.

use std::ffi::OsStr;
use std::path::{Path, PathBuf};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tddy_daemon_extensions::WorktreeSnapshot;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectStore;
use tddy_remote_shell_api::api::RemoteShell;
use tddy_rpc::Status;
use tddy_worktree_service_api::api::host_worktrees::{
    BoundedGit, HostWorktrees, LocalWorktreeRemoval, RoomGit, TargetWorktreeRemoval,
    WorktreeLossReads, WorktreeMeasurement,
};
use tddy_worktree_service_api::api::filesystem_space::{FilesystemSpace, FilesystemSpaceProbe};
use tddy_worktree_service_api::api::git_key_gate::{GitKeyGate, KeyAsking};
use tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner;
use tddy_worktree_service_api::api::session_worktree_removal::{
    SessionWorktreeRemoval, WorktreeRemovalOutcome,
};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_api::api::worktree_inspection::{RemoteKeySettling, WorktreeInspection};
use tddy_worktree_service_rules::files::{WorktreeEntry, WorktreeFileContent};
use tddy_worktree_service_rules::loss::{SyncState, WorktreeLoss, WorktreeSyncError};
use tddy_worktree_service_rules::removal::{CleanWorktreeError, RemoveWorktreeError};
use tddy_worktree_service_rules::session_git_ops::{
    GitOp, GitOpError, GitOpOutcome, PushIdentity,
};
use tddy_worktree_service_rules::session_target::SessionTarget;
use tddy_worktree_service_rules::sizes::WorktreeDiffRow;

use crate::{
    bazel_cache, filesystem_space, git_key_gate, service, session_git_ops, target_worktrees,
    worktree_diff, worktree_files, worktree_loss, worktree_measurement, worktree_sync, worktrees,
};

/// The worktree operations of a daemon, on this host and on a session's target.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitHostWorktrees;

impl HostWorktrees for GitHostWorktrees {}

impl WorktreeInspection for GitHostWorktrees {
    fn clean_worktree_under_repo(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), CleanWorktreeError> {
        worktrees::clean_worktree_under_repo(git, repo_root, worktree_path)
    }

    fn worktree_path_is_listed(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> bool {
        worktrees::worktree_path_is_listed(git, repo_root, worktree_path)
    }

    fn list_worktree_diff_rows(&self, git: &GitProgram, main_repo: &Path) -> Vec<WorktreeDiffRow> {
        worktree_diff::list_worktree_diff_rows(git, main_repo)
    }

    fn read_sync_state(
        &self,
        git: &GitProgram,
        worktree: &Path,
    ) -> Result<SyncState, WorktreeSyncError> {
        worktree_sync::read_sync_state(git, worktree)
    }

    fn project_main_repo_on_host(
        &self,
        projects: &dyn ProjectStore,
        user_dirs: &dyn UserDirs,
        tddy_data_dir: &Path,
        os_user: &str,
        local_id: &str,
        project_id: &str,
    ) -> Result<PathBuf, Status> {
        service::project_main_repo_on_host(
            projects,
            user_dirs,
            tddy_data_dir,
            os_user,
            local_id,
            project_id,
        )
    }
}

#[async_trait]
impl RemoteKeySettling for GitHostWorktrees {
    async fn settle_the_remote_key(
        &self,
        git: &GitProgram,
        gate: &dyn GitKeyGate,
        worktree: &Path,
        remote: &str,
        os_user: &str,
        asking: KeyAsking,
    ) -> Result<(), WorktreeSyncError> {
        git_key_gate::settle_the_remote_key(git, gate, worktree, remote, os_user, asking).await
    }
}

impl FilesystemSpaceProbe for GitHostWorktrees {
    fn local_filesystem_space(&self, path: &Path) -> Option<FilesystemSpace> {
        filesystem_space::local_filesystem_space(path)
    }
}

impl SessionGitOpRunner for GitHostWorktrees {
    fn run_git_op(
        &self,
        git: &GitProgram,
        target: &SessionTarget,
        op: GitOp,
        push_identity: &PushIdentity,
    ) -> Result<GitOpOutcome, GitOpError> {
        session_git_ops::run_git_op(git, target, op, push_identity)
    }
}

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
