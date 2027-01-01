//! The queue's trunk (`#queue-truth` 12/12): on each inbox event for the trunk — a new tip, its
//! checks changing — the daemon re-reads it. The queue keeps `WorkQueue.trunk`; a red trunk holds
//! every item with an open PR (`trunk.red`) and a new tip marks each item how far behind it is
//! (`trunk.behind`). Every change is a `work_queue` activity; an unchanged reading writes nothing.

use std::sync::Arc;

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;

use crate::api::state_sync::{QueueStateSync, StateSyncError, TrunkReadings};

/// The source trunk state is written as.
pub const TRUNK_SOURCE: &str = "trunk";
/// The signal an item's distance from the trunk shows under.
pub const TRUNK_BEHIND_KEY: &str = "trunk.behind";

pub struct QueueTrunkSync {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    readings: Arc<dyn TrunkReadings>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl QueueTrunkSync {
    pub fn new(
        queues: SessionWorkQueues,
        door: Arc<dyn QueueStateSync>,
        readings: Arc<dyn TrunkReadings>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            queues,
            door,
            readings,
            clock,
        }
    }

    /// Re-read the trunk of `queue_owner_session_id`'s queue and record what changed.
    pub async fn refresh(&self, queue_owner_session_id: &str) -> Result<(), StateSyncError> {
        // TODO(trunk-readiness): implement
        let _ = (
            &self.queues,
            &self.door,
            &self.readings,
            &self.clock,
            queue_owner_session_id,
        );
        Ok(())
    }
}
