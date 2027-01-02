//! The queue's trunk (`#queue-truth` 12/12): on each inbox event for the trunk — a new tip, its
//! checks changing — the daemon re-reads it. The queue keeps `WorkQueue.trunk`; a red trunk holds
//! every item with an open PR (`trunk.red`) and a new tip marks each item how far behind it is
//! (`trunk.behind`, from GitHub's `mergeable_state`, with no count). Each change to an item's signals
//! is a `work_queue` activity; an unchanged reading writes and announces nothing.

use std::sync::Arc;

use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;

use tddy_work_queue_rules::trunk_state::{next_trunk, trunk_signals};

use super::door::store_error;
use crate::api::state_sync::{QueueStateSync, SessionItemRef, StateSyncError, TrunkReadings};

/// The source trunk state is written as.
pub const TRUNK_SOURCE: &str = "trunk";
pub use tddy_work_queue_rules::trunk_state::TRUNK_BEHIND_KEY;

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

    /// Re-read the trunk of `queue_owner_session_id`'s queue and record what changed: the queue's
    /// `trunk` when its tip or checks moved, and each item's `trunk.red` and `trunk.behind` through
    /// the door. A reading that says what the queue already holds writes and announces nothing.
    pub async fn refresh(&self, queue_owner_session_id: &str) -> Result<(), StateSyncError> {
        let reading = self
            .readings
            .read_trunk(queue_owner_session_id)
            .await
            .map_err(|reason| StateSyncError::Store(format!("trunk reading: {reason}")))?;
        let now = (self.clock)();
        let record = self
            .queues
            .update(queue_owner_session_id, |queue| {
                queue.trunk = Some(next_trunk(
                    queue.trunk.as_ref(),
                    &reading.branch,
                    &reading.tip_sha,
                    &reading.checks,
                    now,
                ));
            })
            .map_err(|error| store_error(queue_owner_session_id, error))?;
        let Some(trunk) = record.queue.trunk.as_ref() else {
            return Ok(());
        };
        for item in record.queue.nodes.iter().filter(|item| !item.is_group()) {
            let target = SessionItemRef {
                queue_owner_session_id: queue_owner_session_id.to_string(),
                item_id: item.node_id.clone(),
            };
            let writes = trunk_signals(item, trunk, &reading.behind);
            self.door.apply(&target, &writes, TRUNK_SOURCE).await?;
        }
        Ok(())
    }
}
