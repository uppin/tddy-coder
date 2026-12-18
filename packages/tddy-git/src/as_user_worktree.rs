//! Local-repository git worktree operations driven through a [`RemoteShell`]
//! (`#supervised-rpi5 4/5`).
//!
//! On a supervised host (`DAEMON_USER=tddy` != `os_user=mantas`), the daemon cannot traverse
//! `0700 /home/mantas`, cannot open `mantas`'s ssh-agent socket, and triggers git's safe-directory
//! check if it invokes `git` in-process. Driving the exact same git worktree operations through
//! `OsUserShell` (`RemoteShell`) executes every command as `os_user` while leaving session-dir
//! changeset management in the daemon.

use std::path::{Path, PathBuf};

use tddy_remote_shell::RemoteShell;

/// Check whether `repo_root` exists as a directory from `shell`'s OS-user vantage point.
pub async fn check_repo_dir_exists(
    shell: &dyn RemoteShell,
    repo_root: &Path,
) -> Result<bool, String> {
    // TODO(as-user-worktree-ops): implement `[ -d <quoted repo_root> ]` via `shell`.
    let _ = (shell, repo_root);
    Err("as-user repo existence check not implemented".to_string())
}

/// Resolve the default integration base ref (`origin/master`, `origin/main`, `origin/HEAD`, or
/// detected remote) inside `repo_root` through `shell`.
pub async fn resolve_default_base_ref_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
) -> Result<String, String> {
    // TODO(as-user-worktree-ops): implement resolving the default `<remote>/<branch>` ref via `shell`.
    let _ = (shell, repo_root);
    Err("as-user default base ref resolution not implemented".to_string())
}

/// Fetch `ref_spec` in `repo_root` through `shell` with `GIT_TERMINAL_PROMPT=0`.
pub async fn fetch_ref_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    ref_spec: &str,
) -> Result<(), String> {
    // TODO(as-user-worktree-ops): implement `GIT_TERMINAL_PROMPT=0 git -C <repo> fetch ...` via `shell`.
    let _ = (shell, repo_root, ref_spec);
    Err("as-user git fetch not implemented".to_string())
}

/// Parse `git worktree list --porcelain` stdout to find an existing worktree checked out on
/// `refs/heads/<branch>`.
#[must_use]
pub fn parse_worktree_list_porcelain(stdout: &str, branch: &str) -> Option<PathBuf> {
    // TODO(as-user-worktree-ops): implement parsing `worktree <path>` / `branch refs/heads/<name>` blocks.
    let _ = (stdout, branch);
    None
}

/// Look up an existing worktree for `branch` in `repo_root` through `shell`.
pub async fn find_existing_worktree_for_branch_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    branch: &str,
) -> Result<Option<PathBuf>, String> {
    // TODO(as-user-worktree-ops): implement running `git -C <repo> worktree list --porcelain` via `shell`
    // and parsing with `parse_worktree_list_porcelain`.
    let _ = (shell, repo_root, branch);
    Err("as-user worktree lookup not implemented".to_string())
}

/// Create a new branch worktree under `<repo_root>/.worktrees/<worktree_name>` through `shell`,
/// retrying with a collision suffix if `branch` already exists. Returns `(worktree_path, actual_branch)`.
pub async fn create_worktree_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    worktree_name: &str,
    branch: &str,
    base_ref: Option<&str>,
) -> Result<(PathBuf, String), String> {
    // TODO(as-user-worktree-ops): implement `git -C <repo> worktree add -b <branch> <path> [base_ref]`
    // with collision retry via `shell`.
    let _ = (shell, repo_root, worktree_name, branch, base_ref);
    Err("as-user worktree creation not implemented".to_string())
}

/// Add a worktree for an existing branch under `<repo_root>/.worktrees/<worktree_name>` through `shell`.
pub async fn add_worktree_for_existing_branch_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    worktree_name: &str,
    branch: &str,
) -> Result<PathBuf, String> {
    // TODO(as-user-worktree-ops): implement `git -C <repo> worktree add <path> <branch>` via `shell`.
    let _ = (shell, repo_root, worktree_name, branch);
    Err("as-user existing-branch worktree add not implemented".to_string())
}

/// Cut or reuse a detached session home worktree under
/// `<repo_root>/.worktrees/<project_id>/homes/<session_id>` at `trunk_ref` through `shell`.
pub async fn ensure_home_worktree_via_shell(
    shell: &dyn RemoteShell,
    repo_root: &Path,
    project_id: &str,
    session_id: &str,
    trunk_ref: &str,
) -> Result<PathBuf, String> {
    // TODO(as-user-worktree-ops): implement detached home worktree creation via `shell`.
    let _ = (shell, repo_root, project_id, session_id, trunk_ref);
    Err("as-user home worktree creation not implemented".to_string())
}

/// Push `branch` to `remote` (`git -C <worktree> push -u <remote> <branch>`) through `shell`.
pub async fn push_branch_via_shell(
    shell: &dyn RemoteShell,
    worktree_path: &Path,
    remote: &str,
    branch: &str,
) -> Result<(), String> {
    // TODO(as-user-worktree-ops): implement `GIT_TERMINAL_PROMPT=0 git -C <wt> push -u <remote> <branch>` via `shell`.
    let _ = (shell, worktree_path, remote, branch);
    Err("as-user git push not implemented".to_string())
}

/// Read `(head_sha, branch_name)` of `worktree_path` through `shell`.
pub async fn read_worktree_head_and_branch_via_shell(
    shell: &dyn RemoteShell,
    worktree_path: &Path,
) -> Result<(String, String), String> {
    // TODO(as-user-worktree-ops): implement `git -C <wt> rev-parse HEAD` and `rev-parse --abbrev-ref HEAD` via `shell`.
    let _ = (shell, worktree_path);
    Err("as-user worktree head/branch read not implemented".to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn parse_worktree_list_porcelain_matches_exact_branch_ref() {
        // Given porcelain output with main checkout and two linked worktrees
        let stdout = "\
worktree /home/mantas/repos/app
HEAD 1111111111111111111111111111111111111111
branch refs/heads/master

worktree /home/mantas/repos/app/.worktrees/feat-a
HEAD 2222222222222222222222222222222222222222
branch refs/heads/feature/a

worktree /home/mantas/repos/app/.worktrees/feat-a-2
HEAD 3333333333333333333333333333333333333333
branch refs/heads/feature/a-2
";

        // When searching for `feature/a`
        let found = parse_worktree_list_porcelain(stdout, "feature/a");

        // Then only the exact branch worktree path is returned (not `feature/a-2`)
        assert_eq!(
            found,
            Some(PathBuf::from("/home/mantas/repos/app/.worktrees/feat-a"))
        );
    }
}
