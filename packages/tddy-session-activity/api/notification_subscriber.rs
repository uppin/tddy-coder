//! A consumer of session notifications.

use async_trait::async_trait;
use tddy_daemon_kernel_api::api::session_notification::SessionNotification;
use tokio::sync::broadcast;

/// A consumer of session notifications.
///
/// `wants` is asked before `deliver`, so a subscriber that sends over a network is never handed an
/// event it would only discard.
#[async_trait]
pub trait SessionNotificationSubscriber: Send + Sync {
    /// Short identifier for log lines.
    fn name(&self) -> &'static str;

    /// Whether this subscriber wants `notification`.
    fn wants(&self, notification: &SessionNotification) -> bool;

    /// Deliver `notification`. An error is logged by the bus and never propagated to the RPC that
    /// published (PRD NFR3).
    async fn deliver(&self, notification: &SessionNotification) -> anyhow::Result<()>;

    /// A receiver on this subscriber's fan-out channel, for the subscriber that exists to relay
    /// notifications to connected clients. `None` — the default — for subscribers that deliver
    /// somewhere else entirely: a Telegram send has nothing to hand a browser.
    fn client_relay(&self) -> Option<broadcast::Receiver<SessionNotification>> {
        None
    }
}
