//! The door over the host's session work queues.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::changeset::{QueueChange, WorkQueue};
use tddy_changeset_api::api::session_work_queue::{SessionWorkQueueError, SessionWorkQueues};
use tddy_work_queue_rules::item_signals::{apply_signal_writes, wakes_the_owner, SignalWrite};

use crate::api::state_sync::{
    QueueActivity, QueueActivitySink, QueueStateSync, SessionItemRef, StateSyncError,
};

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
        let owner = item.queue_owner_session_id.as_str();
        let now = (self.clock)();
        let mut applied = Ok(Vec::new());
        let record = self
            .queues
            .update(owner, |queue| {
                applied = apply_signal_writes(queue, &item.item_id, writes, source, now);
            })
            .map_err(|error| store_error(owner, error))?;
        let changes = applied.map_err(|refusal| StateSyncError::Refused(refusal.to_string()))?;
        for change in &changes {
            self.sink
                .announce(activity(owner, &record.queue, change))
                .await;
        }
        Ok(changes)
    }
}

pub(super) fn store_error(owner: &str, error: SessionWorkQueueError) -> StateSyncError {
    match error {
        SessionWorkQueueError::NoQueue { .. } => StateSyncError::NoQueue {
            queue_owner_session_id: owner.to_string(),
        },
        other => StateSyncError::Store(other.to_string()),
    }
}

/// The activity announcing `change`: it wakes the owner when the signal now stands in a tone that
/// asks for attention (`queue` is the queue as written, which holds that signal).
fn activity(owner: &str, queue: &WorkQueue, change: &QueueChange) -> QueueActivity {
    let tone = queue
        .nodes
        .iter()
        .filter(|item| item.node_id == change.item_id)
        .flat_map(|item| &item.signals)
        .find(|signal| signal.key == change.key)
        .map(|signal| &signal.tone);
    let what = match &change.after {
        Some(text) => text.clone(),
        None => format!("cleared {}", change.key),
    };
    QueueActivity {
        queue_owner_session_id: owner.to_string(),
        text: format!(
            "{}: {what} [{}] (queue revision {})",
            change.item_id, change.key, change.revision
        ),
        wakes_the_owner: wakes_the_owner(tone),
        change: change.clone(),
    }
}
