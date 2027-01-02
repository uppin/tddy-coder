//! How a stalled or recovered target feed is told, besides the signal on the item.

use async_trait::async_trait;
use tddy_work_queue_api::api::state_sync::{FeedAnnouncement, FeedAnnouncer};

/// Logs a feed's stall and recovery.
///
/// The operator-facing notification for a target session's stalled, unreachable or unfollowed feed
/// is `fix/remote-session-events-relay`'s `hook_relay` source, published by the follower itself.
/// This node adds the `session.events` signal on the item — which wakes the queue's owner — and
/// does not add a second notification source beside it.
// TODO(queue-truth): publish a lag the follower cannot see (a stream that stays open and delivers
// nothing) as that `hook_relay` notification once it is in this branch's base — see
// `docs/dev/todo/2027-01-02-target-feed-lag-not-yet-a-hook-relay-notification.md`.
pub struct LoggedFeedAnnouncer;

#[async_trait]
impl FeedAnnouncer for LoggedFeedAnnouncer {
    async fn announce(&self, announcement: FeedAnnouncement) {
        match announcement {
            FeedAnnouncement::Stalled {
                session_id,
                since_unix_ms,
                reason,
            } => log::warn!(
                "the events of target session {session_id} have been stalled since \
                 {since_unix_ms} (unix ms): {reason}"
            ),
            FeedAnnouncement::Recovered { session_id } => {
                log::info!("the events of target session {session_id} are flowing again")
            }
        }
    }
}
