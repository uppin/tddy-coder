//! Item state from a session on a Coder target (`#queue-truth` 5/12). No daemon runs there: the
//! daemon that holds the session reads the target's item-state file with short, bounded reads and
//! writes what changed through the door — this daemon's, or cross-host-sync's route behind the same
//! port when the queue is elsewhere. The same read measures the hook log against the follower, so a
//! stalled follower shows on the item and is told to the operator.

use std::sync::{Arc, Mutex};

use tddy_work_queue_rules::target_staleness::FeedWatch;

use crate::api::state_sync::{
    FeedAnnouncer, FollowerProgress, QueueStateSync, SessionItemRef, StateSyncError, TargetFiles,
};

/// The source a target's state is written as.
pub const TARGET_STATE_SOURCE: &str = "target-state";

/// One target session's reconciler; the daemon runs [`Self::reconcile`] every 15 s and on every
/// line its follower delivers.
pub struct TargetStateReconciler {
    session_id: String,
    item: SessionItemRef,
    files: Arc<dyn TargetFiles>,
    follower: Arc<dyn FollowerProgress>,
    door: Arc<dyn QueueStateSync>,
    announcer: Arc<dyn FeedAnnouncer>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    feed: Mutex<FeedWatch>,
}

/// What a reconciler is built from.
pub struct TargetStateParts {
    pub session_id: String,
    pub item: SessionItemRef,
    pub files: Arc<dyn TargetFiles>,
    pub follower: Arc<dyn FollowerProgress>,
    pub door: Arc<dyn QueueStateSync>,
    pub announcer: Arc<dyn FeedAnnouncer>,
    pub clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl TargetStateReconciler {
    pub fn new(parts: TargetStateParts) -> Self {
        Self {
            session_id: parts.session_id,
            item: parts.item,
            files: parts.files,
            follower: parts.follower,
            door: parts.door,
            announcer: parts.announcer,
            clock: parts.clock,
            feed: Mutex::new(FeedWatch::default()),
        }
    }

    /// One pass: read the state file and write what changed; measure the feed and show or clear a
    /// stall. A state file this daemon cannot read is an error, and nothing is applied.
    pub async fn reconcile(&self) -> Result<(), StateSyncError> {
        // TODO(target-sync): implement
        let _ = (
            &self.session_id,
            &self.item,
            &self.files,
            &self.follower,
            &self.door,
            &self.announcer,
            &self.clock,
            &self.feed,
        );
        Ok(())
    }
}
