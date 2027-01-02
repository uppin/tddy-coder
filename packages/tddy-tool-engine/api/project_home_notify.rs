//! What `NotifyOperator` needs from its host.

use async_trait::async_trait;
use tddy_service_interface::proto::activity::NotificationLevel;
use tddy_worktree_service_rules::session_target::HomeCaller;

/// One notice for the calling session's operator, as the daemon publishes it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OperatorNotice {
    pub title: String,
    pub body_markdown: String,
    pub level: NotificationLevel,
    pub sound: bool,
}

/// What the tool needs from the daemon: publishing a notice for the calling session.
#[async_trait]
pub trait ProjectHomeNotifyPort: Send + Sync {
    /// Publish `notice` for `home`'s session as one `AGENT` attention notification. An error names
    /// why it was not published: an over-long title or body, or a session the daemon cannot
    /// publish for.
    ///
    /// The default refuses, so a port that publishes nothing need not name it.
    async fn notify_operator(
        &self,
        home: &HomeCaller,
        notice: OperatorNotice,
    ) -> Result<(), String> {
        let _ = (home, notice);
        Err("this host publishes no operator notifications".to_string())
    }
}
