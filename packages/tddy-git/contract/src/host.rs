//! The ports of the git that runs through a shell, and the one object a session host is given.

use std::fmt::Debug;
use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tddy_remote_shell_contract::RemoteShell;

use crate::{GitPlumbing, RemoteCheckout, RemoteCheckoutError, RemoteWorktreeRequest};

/// Git and path probes run through the shell of the OS user who owns the repository.
#[async_trait]
pub trait UserShellGit: Send + Sync + Debug {
    /// The default remote name of `repo_root`; `None` on a detached HEAD or no upstream.
    async fn detect_default_remote_name_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<Option<String>, String>;

    /// Remote-tracking branches under `<remote>/`, most recent commit first, up to `limit`.
    async fn list_recent_remote_branches_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        remote: &str,
        limit: usize,
    ) -> Result<Vec<String>, String>;

    /// `path` with symlinks and `..` resolved, as the shell's user sees it.
    async fn canonicalize_dir_via_shell(
        &self,
        shell: &dyn RemoteShell,
        path: &Path,
    ) -> Result<PathBuf, String>;

    /// Whether `repo_root` is a directory.
    async fn check_repo_dir_exists(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<bool, String>;

    /// The remote-tracking base ref a cut that names none branches from.
    async fn resolve_default_base_ref_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
    ) -> Result<String, String>;

    /// Fetch `ref_spec`.
    async fn fetch_ref_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        ref_spec: &str,
    ) -> Result<(), String>;

    /// The worktree that has `branch` checked out.
    async fn find_existing_worktree_for_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        branch: &str,
    ) -> Result<Option<PathBuf>, String>;

    /// Add a worktree on a new `branch`, retrying with suffixed names when it exists.
    async fn create_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        worktree_name: &str,
        branch: &str,
        base_ref: Option<&str>,
    ) -> Result<(PathBuf, String), String>;

    /// Add a worktree on an existing local `branch`.
    async fn add_worktree_for_existing_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        worktree_name: &str,
        branch: &str,
    ) -> Result<PathBuf, String>;

    /// Create the session's own home worktree unless it exists, and return its path.
    async fn ensure_home_worktree_via_shell(
        &self,
        shell: &dyn RemoteShell,
        repo_root: &Path,
        project_id: &str,
        session_id: &str,
        trunk_ref: &str,
    ) -> Result<PathBuf, String>;

    /// Push `branch` to `remote` from `worktree_path`.
    async fn push_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        worktree_path: &Path,
        remote: &str,
        branch: &str,
    ) -> Result<(), String>;

    /// The `HEAD` commit and branch of `worktree_path`.
    async fn read_worktree_head_and_branch_via_shell(
        &self,
        shell: &dyn RemoteShell,
        worktree_path: &Path,
    ) -> Result<(String, String), String>;
}

/// A session's checkout on a target.
#[async_trait]
pub trait TargetCheckouts: Send + Sync + Debug {
    /// Cut `request`'s worktree on the target `shell` reaches.
    async fn setup_remote_worktree(
        &self,
        shell: &dyn RemoteShell,
        request: &RemoteWorktreeRequest,
    ) -> Result<RemoteCheckout, RemoteCheckoutError>;
}

/// The git a session host is given, as one object.
pub trait HostGit: GitPlumbing + UserShellGit + TargetCheckouts {}

impl<T: GitPlumbing + UserShellGit + TargetCheckouts + ?Sized> HostGit for T {}
