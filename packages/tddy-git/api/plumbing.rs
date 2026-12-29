//! The port over the `git` plumbing that spawns `git`: every method replaces a free function of
//! `tddy-git`, which implements the port with its unit struct `GitCli`.

use std::path::{Path, PathBuf};
use std::process::Output;

use tddy_git_exec_contract::GitProgram;

/// The `git` plumbing a caller runs against a repository. Every method spawns `git`, so none of
/// it can live in an interface as a free function; the wiring passes an implementation in.
pub trait GitPlumbing: Send + Sync {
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
}
