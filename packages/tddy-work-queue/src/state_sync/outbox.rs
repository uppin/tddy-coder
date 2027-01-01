//! The batches waiting for a queue's host (`#queue-truth` 4/12): kept on this daemon's disk until the
//! host acknowledges them, the latest state per (queue, item, key) only.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_fs_contract::Fs;

use crate::api::state_sync::{RemoteItemSignals, StateSyncError};

/// A batch waiting for `queue_daemon_instance_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingBatch {
    pub queue_daemon_instance_id: String,
    pub batch: RemoteItemSignals,
}

/// The outbox file (`<data>/queue-sync-outbox.json`), rewritten whole and atomically through the
/// filesystem port on every change.
pub struct SyncOutbox {
    fs: Arc<dyn Fs>,
    path: PathBuf,
}

impl SyncOutbox {
    /// The outbox at `path`, with whatever a previous run left in it.
    pub fn open(fs: Arc<dyn Fs>, path: impl Into<PathBuf>) -> Result<Self, StateSyncError> {
        Ok(Self {
            fs,
            path: path.into(),
        })
    }

    /// Keep `batch` for `queue_daemon_instance_id`. A write to a (queue, item, key) already
    /// waiting replaces the waiting one: only the latest state is delivered.
    pub fn enqueue(
        &self,
        queue_daemon_instance_id: &str,
        batch: RemoteItemSignals,
    ) -> Result<(), StateSyncError> {
        // TODO(cross-host-sync): implement
        let _ = (&self.fs, &self.path, queue_daemon_instance_id, batch);
        Ok(())
    }

    /// What waits, oldest first.
    pub fn pending(&self) -> Result<Vec<PendingBatch>, StateSyncError> {
        // TODO(cross-host-sync): implement
        Ok(Vec::new())
    }

    /// Forget the batch `origin_daemon_instance_id` sent as `sequence`: its host applied it.
    pub fn acknowledge(
        &self,
        origin_daemon_instance_id: &str,
        sequence: u64,
    ) -> Result<(), StateSyncError> {
        // TODO(cross-host-sync): implement
        let _ = (origin_daemon_instance_id, sequence);
        Ok(())
    }
}
