//! What a session host asks of worktrees: the ports over everything that starts `git`, walks a
//! tree or drives a target. The daemon's wiring installs the implementation; a host given none
//! refuses by name rather than skipping the work.

use std::ffi::OsStr;
use std::path::Path;
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tddy_daemon_extensions::WorktreeSnapshot;
use tddy_git_exec_contract::GitProgram;
use tddy_remote_shell_api::api::RemoteShell;
use tddy_rpc::Status;
use tddy_worktree_service_rules::loss::{WorktreeLoss, WorktreeSyncError};
use tddy_worktree_service_rules::removal::RemoveWorktreeError;
use tddy_worktree_service_rules::sizes::WorktreeSnapshotRow;

use super::filesystem_space::FilesystemSpaceProbe;
use super::session_worktree_removal::SessionWorktreeRemoval;
use super::worktree_files::WorktreeFiles;
use super::worktree_inspection::{RemoteKeySettling, WorktreeInspection};

/// Removing a worktree of this host.
pub trait LocalWorktreeRemoval: Send + Sync {
    /// `git worktree remove` of a listed secondary worktree of `repo_root`.
    fn remove_worktree_under_repo(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), RemoveWorktreeError>;

    /// Remove a worktree even when it holds changes, and see that it is gone.
    fn force_remove_worktree_under_repo(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), RemoveWorktreeError>;

    /// Release the Bazel output base of a removed worktree.
    fn release_bazel_cache_on_this_host(&self, worktree: &Path);
}

/// Removing a worktree on a session's target, through its shell.
#[async_trait]
pub trait TargetWorktreeRemoval: Send + Sync {
    /// Whether `path` is on the target's disk.
    async fn target_path_is_present(
        &self,
        shell: &dyn RemoteShell,
        path: &str,
    ) -> Result<bool, Status>;

    /// Remove `worktree` of `repo` even when it holds changes.
    async fn force_remove_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo: &str,
        worktree: &str,
    ) -> Result<(), Status>;

    /// Remove a target worktree and see that it is gone.
    async fn remove_target_worktree(
        &self,
        shell: &dyn RemoteShell,
        worktree: &str,
    ) -> Result<(), Status>;
}

/// Reading what removing a worktree would lose.
#[async_trait]
pub trait WorktreeLossReads: Send + Sync {
    fn read_local_worktree_loss(
        &self,
        git: &GitProgram,
        worktree: &Path,
        base: Option<&str>,
    ) -> Result<WorktreeLoss, WorktreeSyncError>;

    async fn read_target_worktree_loss(
        &self,
        shell: &dyn RemoteShell,
        worktree: &str,
        base: Option<&str>,
    ) -> Result<WorktreeLoss, Status>;
}

/// Measuring a worktree of this host.
pub trait WorktreeMeasurement: Send + Sync {
    /// What `git` says of `worktree_root`, within `budget`.
    fn snapshot_worktree_within(
        &self,
        git: &GitProgram,
        worktree_root: &Path,
        budget: Duration,
    ) -> WorktreeSnapshot;
}

/// Git in a checkout, each command killed at the caller's deadline.
pub trait BoundedGit: Send + Sync {
    /// The raw stdout of `git args` in `root`, or why it could not be had.
    fn output(
        &self,
        git: &GitProgram,
        root: &Path,
        args: &[&str],
        envs: &[(&str, &OsStr)],
        deadline: Instant,
    ) -> Result<Vec<u8>, String>;

    /// The trimmed stdout of `git args` in `root`, empty when git could not answer.
    fn stdout(&self, git: &GitProgram, root: &Path, args: &[&str], deadline: Instant) -> String;

    /// [`Self::stdout`] with extra environment for the child.
    fn stdout_with(
        &self,
        git: &GitProgram,
        root: &Path,
        args: &[&str],
        envs: &[(&str, &OsStr)],
        deadline: Instant,
    ) -> String;
}

/// What a session room measures its checkout with.
pub trait RoomGit: WorktreeMeasurement + BoundedGit {}

/// What a session host asks of worktrees, given as one object.
pub trait HostWorktrees:
    SessionWorktreeRemoval
    + LocalWorktreeRemoval
    + TargetWorktreeRemoval
    + WorktreeLossReads
    + WorktreeMeasurement
    + WorktreeFiles
    + WorktreeInspection
    + RemoteKeySettling
    + FilesystemSpaceProbe
{
}

/// The sizes of a project's worktrees, walked lazily.
#[async_trait]
pub trait ProjectWorktreeSizes: Send + Sync {
    /// Every worktree of `main_repo` with its diff summary and the size held for it now. Starts no
    /// size walk.
    fn project_worktree_snapshot(
        &self,
        git: &GitProgram,
        main_repo: &Path,
        project_id: &str,
    ) -> Vec<WorktreeSnapshotRow>;

    /// Ask for the size walk of `path`.
    async fn enqueue(&self, project_id: &str, path: &Path);
}
