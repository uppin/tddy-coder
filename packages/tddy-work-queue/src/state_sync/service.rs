//! The queue host's end of the route (`#queue-truth` 4/12): a batch from another daemon is applied
//! through this daemon's door, once per (origin, sequence).

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::changeset::QueueChange;

use crate::api::state_sync::{QueueStateSync, RemoteItemSignals, StateSyncError};

/// Applies remote batches; what `WorkQueueSyncService.ApplyItemSignals` calls in the daemon.
pub struct RemoteSignalsService {
    door: Arc<dyn QueueStateSync>,
    applied: Mutex<BTreeMap<String, u64>>,
}

impl RemoteSignalsService {
    pub fn new(door: Arc<dyn QueueStateSync>) -> Self {
        Self {
            door,
            applied: Mutex::new(BTreeMap::new()),
        }
    }

    /// Apply `batch` through the door; a batch already applied (same origin, same or lower
    /// sequence) changes nothing and is acknowledged again.
    pub async fn apply(
        &self,
        batch: &RemoteItemSignals,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        // TODO(cross-host-sync): implement
        let _ = (&self.door, &self.applied, batch);
        Ok(Vec::new())
    }
}
