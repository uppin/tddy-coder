//! Readiness holds written onto the queue (`#queue-truth` 6/12): on each event that can change a
//! hold — a check starting or finishing, a session's lifecycle, a roster poll — the daemon refreshes
//! the queue, and each item's `limits.*` signals are set or cleared through the door.

use std::sync::Arc;

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;

use crate::api::state_sync::{HoldFactsSource, QueueStateSync, StateSyncError};

/// The source holds are written as.
pub const READINESS_HOLDS_SOURCE: &str = "readiness-holds";

pub struct ReadinessHoldsSync {
    queues: SessionWorkQueues,
    door: Arc<dyn QueueStateSync>,
    facts: Arc<dyn HoldFactsSource>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl ReadinessHoldsSync {
    pub fn new(
        queues: SessionWorkQueues,
        door: Arc<dyn QueueStateSync>,
        facts: Arc<dyn HoldFactsSource>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            queues,
            door,
            facts,
            clock,
        }
    }

    /// Evaluate the queue of `queue_owner_session_id` and write each item's holds; an item whose
    /// holds did not change writes nothing.
    pub async fn refresh(&self, queue_owner_session_id: &str) -> Result<(), StateSyncError> {
        // TODO(readiness-limits): implement
        let _ = (
            &self.queues,
            &self.door,
            &self.facts,
            &self.clock,
            queue_owner_session_id,
        );
        Ok(())
    }
}
