//! A registered hook follower's feed, for a reader that measures the log against the follower
//! without being one (`#queue-truth` 5/12).

use std::sync::Arc;

use tddy_remote_shell::RemoteShell;

use crate::log_follower::offset::FollowOffset;

/// A registered hook follower's feed: where its log lives and how far it has been read.
#[derive(Clone)]
pub struct HookFeed {
    /// The shell the log is followed through.
    pub shell: Arc<dyn RemoteShell>,
    /// The session's worktree on the target.
    pub worktree: std::path::PathBuf,
    /// The hook log's path on the target.
    pub log_path: String,
    offset: FollowOffset,
}

impl HookFeed {
    /// The feed of the hook log in `worktree` on `shell`'s target, read by a follower that keeps
    /// `offset`.
    #[must_use]
    pub fn new(
        shell: Arc<dyn RemoteShell>,
        worktree: std::path::PathBuf,
        offset: FollowOffset,
    ) -> Self {
        Self {
            shell,
            log_path: tddy_core::remote_hook_log_in(&worktree),
            worktree,
            offset,
        }
    }

    /// How many bytes of the log the follower has delivered.
    #[must_use]
    pub fn delivered(&self) -> u64 {
        self.offset.load(&self.log_path)
    }
}
