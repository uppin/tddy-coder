//! The port over the `git` plumbing that spawns `git`: every method replaces a free function of
//! `tddy-git`, which implements the port with its unit struct `GitCli`.
//!
//! The pure ref-name rules of a git caller (local-name derivation, ref validation and slugs) live
//! here too, so that a library may name them.

use std::fmt::Debug;
use std::path::{Path, PathBuf};
use std::process::Output;

use tddy_git_exec_contract::GitProgram;

mod checkout;
pub use checkout::*;
mod home;
pub use home::*;
mod host;
pub use host::*;
mod refs;
pub use refs::{
    local_branch_name, local_branch_name_for_remote, slugify_for_branch,
    validate_chain_pr_integration_base_ref, validate_integration_base_ref,
    FALLBACK_DEFAULT_INTEGRATION_BASE_REF,
};

/// The ssh environment a daemon-run git operation contacts its remote with, once the key it
/// needs has been settled into an agent (`#key-unlock`): the agent's socket, reached in batch
/// mode. `ambient` — no socket named — is every operation that has not settled a key: it keeps
/// inheriting the caller's environment exactly as before, including the configured
/// `GIT_SSH_COMMAND` untouched.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct GitRemoteSshEnv {
    agent_socket: Option<PathBuf>,
}

impl GitRemoteSshEnv {
    /// No settled agent: inherit the caller's environment.
    #[must_use]
    pub fn ambient() -> Self {
        Self { agent_socket: None }
    }

    /// Reach the remote through the ssh-agent at `socket`, in batch mode.
    #[must_use]
    pub fn with_agent_socket(socket: impl Into<PathBuf>) -> Self {
        Self {
            agent_socket: Some(socket.into()),
        }
    }

    /// The agent socket this environment names, when it names one.
    #[must_use]
    pub fn agent_socket(&self) -> Option<&Path> {
        self.agent_socket.as_deref()
    }
}

/// Info about an existing worktree.
#[derive(Debug, Clone)]
pub struct WorktreeInfo {
    pub path: PathBuf,
    pub branch: Option<String>,
}

/// The `git` plumbing a caller runs against a repository. Every method spawns `git`, so none of
/// it can live in an interface as a free function; the wiring passes an implementation in.
pub trait GitPlumbing: Send + Sync + Debug {
    /// The default remote name of `repo_root`, from the main worktree's upstream tracking branch;
    /// `None` on a detached HEAD, a branch with no upstream, or any probe failure.
    fn detect_default_remote_name(&self, git: &GitProgram, repo_root: &Path) -> Option<String>;

    /// The on-disk worktree path checked out for `branch` in `repo_root`, or `None` when the
    /// branch does not resolve or has no worktree.
    fn worktree_path_for_branch(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> Option<PathBuf>;

    /// The branch `worktree_dir` actually has checked out, or `None` when its `HEAD` is detached.
    fn checked_out_branch_name(
        &self,
        git: &GitProgram,
        worktree_dir: &Path,
    ) -> Result<Option<String>, String>;

    /// Run a remote `git` operation (`args` in `dir`) under the bounded remote-git runner, with
    /// the ambient SSH environment; `what` names the operation in the error.
    fn run_remote_git(
        &self,
        git: &GitProgram,
        dir: &Path,
        args: &[&str],
        what: &str,
    ) -> Result<Output, String>;

    /// `(behind, ahead)` of `head_sha` against `base_sha` in `repo_root`.
    fn count_divergence(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        base_sha: &str,
        head_sha: &str,
    ) -> Result<(u32, u32), String>;

    /// Fetch a remote-tracking ref for chain PRs (multi-segment `<remote>/<path>` allowed),
    /// through `ssh_env`.
    fn fetch_chain_pr_integration_base_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String>;

    /// Fetch the given remote-tracking integration base ref (e.g. `origin/main`) with the ambient
    /// SSH environment.
    fn fetch_integration_base(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
    ) -> Result<(), String>;

    /// [`GitPlumbing::fetch_integration_base`] with a settled ssh environment.
    fn fetch_integration_base_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String>;

    /// Fetch the last-resort default integration base, with a settled ssh environment.
    fn fetch_origin_master_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String>;

    /// Fetch a remote ref whether it is a single-segment integration base or a multi-segment
    /// chain ref, with a settled ssh environment.
    fn fetch_ref_for_workflow_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        start_ref: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String>;

    /// Fetch the branch a work-on-selected-branch start is about to check out, from the remote of
    /// `integration_base_ref`, with a settled ssh environment.
    fn fetch_selected_branch_before_checkout_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        integration_base_ref: &str,
        branch: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String>;

    /// Resolve which remote-tracking ref to use when no per-project override is supplied, with
    /// the ambient SSH environment.
    fn resolve_default_integration_base_ref(
        &self,
        git: &GitProgram,
        repo_root: &Path,
    ) -> Result<String, String>;

    /// [`GitPlumbing::resolve_default_integration_base_ref`] with a settled ssh environment.
    fn resolve_default_integration_base_ref_with_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String>;

    /// Resolve the default integration base ref using an explicit preferred remote when the
    /// caller has one, with the ambient SSH environment.
    fn resolve_default_integration_base_ref_with_remote(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        preferred_remote: Option<&str>,
    ) -> Result<String, String>;

    /// [`GitPlumbing::resolve_default_integration_base_ref_with_remote`] with a settled ssh
    /// environment.
    fn resolve_default_integration_base_ref_with_remote_and_ssh_env(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        preferred_remote: Option<&str>,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<String, String>;

    /// The first `<branch>-<n>` (`n` from 1) that no local branch in `repo_root` holds.
    fn first_free_suffixed_branch_name(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> String;

    /// Commit sha of `<remote>/<branch>` in `repo_root`, or `None` when the branch has no
    /// remote-tracking ref there.
    fn remote_branch_ref_sha(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch: &str,
    ) -> Option<String>;

    /// Remote-tracking branches under `<remote>/`, most recent commit first, up to `limit`
    /// entries.
    fn list_recent_remote_branches(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        remote: &str,
        limit: usize,
    ) -> Result<Vec<String>, String>;

    /// Like [`GitPlumbing::list_recent_remote_branches`], but skips the first `skip` qualifying
    /// remote branches, then returns up to `limit` entries.
    fn list_recent_remote_branches_skip(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        remote: &str,
        skip: usize,
        limit: usize,
    ) -> Result<Vec<String>, String>;

    /// Push a local branch to `remote` and set it as the upstream, run inside `worktree_dir`,
    /// with a settled ssh environment.
    fn push_new_branch_to_remote_with_ssh_env(
        &self,
        git: &GitProgram,
        worktree_dir: &Path,
        branch: &str,
        remote: &str,
        ssh_env: &GitRemoteSshEnv,
    ) -> Result<(), String>;

    /// Create a new git worktree at `.worktrees/<name>` on a new `branch`, from `start_point`
    /// when named. Returns the absolute path to the worktree.
    fn create_worktree_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
        start_point: Option<&str>,
    ) -> Result<PathBuf, String>;

    /// Create a worktree like [`GitPlumbing::create_worktree_on`], retrying with suffixed
    /// branch/worktree names when the branch already exists.
    fn create_worktree_with_retry(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
        start_point: Option<&str>,
    ) -> Result<(PathBuf, String), String>;

    /// Add a linked worktree at `.worktrees/<name>` checked out to an existing local `branch`.
    fn add_worktree_for_existing_branch_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        name: &str,
        branch: &str,
    ) -> Result<PathBuf, String>;

    /// The worktree to reuse for `branch_ref`, or `Ok(None)` when `branch_ref` does not resolve
    /// in `repo_root`.
    fn try_find_existing_worktree_for_branch_ref(
        &self,
        git: &GitProgram,
        repo_root: &Path,
        branch_ref: &str,
    ) -> Result<Option<PathBuf>, String>;

    /// Remove the worktree at `worktree_path` from `repo_root`.
    fn remove_worktree_on(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        repo_root: &Path,
        worktree_path: &Path,
    ) -> Result<(), String>;

    /// Every worktree of `repo_root`: the main worktree and any linked worktrees.
    fn list_worktrees(
        &self,
        git: &GitProgram,
        repo_root: &Path,
    ) -> Result<Vec<WorktreeInfo>, String>;

    /// Create the session's own home worktree — detached at the fetched main branch ref — unless it
    /// already exists, and return its path.
    fn ensure_session_home_worktree(
        &self,
        git: &GitProgram,
        fs: &dyn tddy_fs_contract::Fs,
        cut: HomeWorktreeCut<'_>,
    ) -> Result<PathBuf, HomeWorktreeError>;

    /// Fetch `main_branch_ref` and fast-forward the home worktree to it.
    fn fast_forward_home_worktree(
        &self,
        git: &GitProgram,
        home: &Path,
        main_branch_ref: &str,
    ) -> Result<(), HomeWorktreeError>;

    /// The commit `worktree` was cut from, and how far behind its upstream it is.
    fn cut_base(&self, git: &GitProgram, worktree: &Path) -> Result<CutBase, String>;

    /// The branch checked out in `worktree`.
    fn branch_of_worktree(&self, git: &GitProgram, worktree: &Path) -> Result<String, String>;

    /// Fetch the trunk's branch and report where `home` stands against it.
    fn base_freshness(
        &self,
        git: &GitProgram,
        home: &Path,
        trunk_ref: &str,
    ) -> Result<BaseFreshness, String>;

    /// Fetch the trunk's branch and fast-forward `home` to it, reporting where it then stands.
    fn refresh_home(
        &self,
        git: &GitProgram,
        home: &Path,
        trunk_ref: &str,
    ) -> Result<BaseFreshness, RefreshRefusal>;
}
