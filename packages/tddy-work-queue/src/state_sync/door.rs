//! The door over the host's session work queues.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::QueueChange;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_work_queue_rules::item_signals::SignalWrite;

use crate::api::state_sync::{QueueActivitySink, QueueStateSync, SessionItemRef, StateSyncError};

/// [`QueueStateSync`] over the queues this host stores: the writes are applied inside the record's
/// lock ([`SessionWorkQueues::update`]), which writes — and raises the revision — only when a signal
/// changed; each change is then announced through the sink, after the write returned.
pub struct StoreStateSync {
    queues: SessionWorkQueues,
    sink: Arc<dyn QueueActivitySink>,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
}

impl StoreStateSync {
    /// A door over `queues`, announcing to `sink` and stamping changes with `clock` (unix ms).
    pub fn new(
        queues: SessionWorkQueues,
        sink: Arc<dyn QueueActivitySink>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            queues,
            sink,
            clock,
        }
    }
}

#[async_trait]
impl QueueStateSync for StoreStateSync {
    async fn apply(
        &self,
        item: &SessionItemRef,
        writes: &[SignalWrite],
        source: &str,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        // TODO(state-sync): implement
        let _ = (&self.queues, &self.sink, &self.clock, item, writes, source);
        Ok(Vec::new())
    }
}
