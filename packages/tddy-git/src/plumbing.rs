//! [`GitCli`]: the [`GitPlumbing`] port implemented over this crate's free functions.

use std::path::{Path, PathBuf};
use std::process::Output;

use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

/// The `git` command line as a [`GitPlumbing`]: a unit struct, since the free functions it calls
/// keep no state of their own.
#[derive(Debug, Clone, Copy, Default)]
pub struct GitCli;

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
}
