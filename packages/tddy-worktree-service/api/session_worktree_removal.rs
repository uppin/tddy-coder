//! Removing a session's worktree through the shell of the machine that holds it.

use async_trait::async_trait;
use tddy_remote_shell_api::api::RemoteShell;

/// Outcome of removing a session's worktree through a [`RemoteShell`].
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum WorktreeRemovalOutcome {
    /// Removed cleanly by `git worktree remove`.
    RemovedByGit,
    /// Worktree directory was already absent; registration pruned.
    AlreadyGone,
    /// `git worktree remove` declined; removed via `rm -rf` fallback and pruned.
    RemovedByFallback,
    /// Not a daemon-managed worktree; left intact when git removal declined.
    LeftIntact,
}

/// The removal of a session's worktree, injected by the wiring.
#[async_trait]
pub trait SessionWorktreeRemoval: Send + Sync {
    /// Remove `worktree` on delete or cancelled start through `shell`: `git worktree remove` from
    /// `repo` when it is known, and, where `allow_rm_fallback` is set and git declines, a verified
    /// `rm -rf` followed by a prune of the registration.
    async fn remove_session_worktree(
        &self,
        shell: &dyn RemoteShell,
        repo: Option<&str>,
        worktree: &str,
        allow_rm_fallback: bool,
    ) -> Result<WorktreeRemovalOutcome, String>;

    /// Run `git -C <repo> worktree prune` through `shell`.
    async fn prune_worktree_registration(
        &self,
        shell: &dyn RemoteShell,
        repo: &str,
    ) -> Result<(), String>;
}
