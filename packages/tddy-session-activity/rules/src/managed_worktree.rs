//! The daemon's managed worktree layout.

use std::path::Path;

/// Pure: does `worktree` sit under the daemon's managed worktree layout?
///
/// Every worktree the daemon creates for a claude-cli/cursor-cli session lives under a
/// `.worktrees` directory inside the project's main repo. A session started against a
/// client-supplied `repo_path` (an arbitrary local checkout) does not, so this returns `false` for
/// it — the signal used to keep the user's checkout from being removed on session deletion.
pub fn is_daemon_managed_worktree(worktree: &Path) -> bool {
    worktree
        .components()
        .any(|c| c.as_os_str() == std::ffi::OsStr::new(".worktrees"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn daemon_managed_worktree_recognised_by_dot_worktrees_layout() {
        // Given — a worktree created under a project's `.worktrees` dir
        let worktree = Path::new("/home/dev/my-repo/.worktrees/claude-cli-abc123");

        // When / Then
        assert!(is_daemon_managed_worktree(worktree));
    }

    #[test]
    fn client_supplied_checkout_is_not_treated_as_daemon_managed() {
        // Given — an arbitrary local checkout passed via `repo_path`
        let checkout = Path::new("/home/dev/some-project");

        // When / Then
        assert!(!is_daemon_managed_worktree(checkout));
    }
}
