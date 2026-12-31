//! Looking at and tidying the worktrees of a project on this host, and the check of the caller
//! that lets code be opened in one. The daemon's wiring installs the implementations.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectStore;
use tddy_rpc::Status;
use tddy_worktree_service_rules::loss::{SyncState, WorktreeSyncError};
use tddy_worktree_service_rules::removal::CleanWorktreeError;
use tddy_worktree_service_rules::sizes::WorktreeDiffRow;

use super::git_key_gate::{GitKeyGate, KeyAsking};

/// Listing, cleaning and reading the state of this host's worktrees.
pub trait WorktreeInspection: Send + Sync {
    /// Discard what `worktree_path`, a listed secondary worktree of `repo_root`, holds.
    fn clean_worktree_under_repo(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), CleanWorktreeError>;

    /// Whether `git worktree list` of `repo_root` names `worktree_path`.
    fn worktree_path_is_listed(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> bool;

    /// Every worktree of `main_repo`, with its diff summary.
    fn list_worktree_diff_rows(&self, git: &GitProgram, main_repo: &Path) -> Vec<WorktreeDiffRow>;

    /// How `worktree` stands against its upstream.
    fn read_sync_state(
        &self,
        git: &GitProgram,
        worktree: &Path,
    ) -> Result<SyncState, WorktreeSyncError>;

    /// The main checkout of `project_id` on the host `local_id`, or the refusal that says why not.
    fn project_main_repo_on_host(
        &self,
        projects: &dyn ProjectStore,
        user_dirs: &dyn UserDirs,
        tddy_data_dir: &Path,
        os_user: &str,
        local_id: &str,
        project_id: &str,
    ) -> Result<PathBuf, Status>;
}

/// Settling the SSH key a remote is reached with, before git runs against it.
#[async_trait]
pub trait RemoteKeySettling: Send + Sync {
    async fn settle_the_remote_key(
        &self,
        git: &GitProgram,
        gate: &dyn GitKeyGate,
        worktree: &Path,
        remote: &str,
        os_user: &str,
        asking: KeyAsking,
    ) -> Result<(), WorktreeSyncError>;
}

/// A worktree a caller may open code in: the caller's own project lists it. And, for a pane that
/// follows a session, that session is the caller's.
pub trait ListedWorktrees: Send + Sync {
    /// The directory of `session_id`, once the caller is known to own it.
    fn resolve_owned_session_dir(
        &self,
        session_token: &str,
        session_id: &str,
    ) -> Result<PathBuf, Status>;

    /// The root of `worktree_path`, once the caller is known and the project lists it.
    fn resolve_listed_worktree(
        &self,
        session_token: &str,
        project_id: &str,
        worktree_path: &str,
    ) -> Result<PathBuf, Status>;
}
