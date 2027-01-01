//! The queue host's end of the route (`#queue-truth` 4/12): a batch from another daemon is applied
//! through this daemon's door, once per (origin, sequence).

use std::collections::{BTreeMap, BTreeSet};
use std::sync::Arc;

use tokio::sync::Mutex;

use tddy_changeset_api::api::changeset::QueueChange;

use crate::api::state_sync::{QueueStateSync, RemoteItemSignals, StateSyncError};

/// Applies remote batches; what `WorkQueueSyncService.ApplyItemSignals` calls in the daemon.
pub struct RemoteSignalsService {
    door: Arc<dyn QueueStateSync>,
    /// The sequences applied, per origin daemon. A set, not a high-water mark: batches of
    /// different items may arrive out of order, and a later one must not make an earlier one look
    /// applied.
    applied: Mutex<BTreeMap<String, BTreeSet<u64>>>,
}

/// How many applied sequences are remembered per origin. An older one arriving again is applied
/// again, which changes nothing: the door answers no change for a signal that already stands so.
const REMEMBERED_PER_ORIGIN: usize = 4096;

impl RemoteSignalsService {
    pub fn new(door: Arc<dyn QueueStateSync>) -> Self {
        Self {
            door,
            applied: Mutex::new(BTreeMap::new()),
        }
    }

    /// Apply `batch` through the door; a batch already applied (same origin, same sequence)
    /// changes nothing and is acknowledged again.
    pub async fn apply(
        &self,
        batch: &RemoteItemSignals,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        // Held across the door's write: a batch sent twice at once is applied once.
        let mut applied = self.applied.lock().await;
        let origin = applied
            .entry(batch.origin_daemon_instance_id.clone())
            .or_default();
        if origin.contains(&batch.sequence) {
            return Ok(Vec::new());
        }
        let changes = self
            .door
            .apply(&batch.item, &batch.writes, &batch.source)
            .await?;
        origin.insert(batch.sequence);
        if origin.len() > REMEMBERED_PER_ORIGIN {
            origin.pop_first();
        }
        Ok(changes)
    }
}
