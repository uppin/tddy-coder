//! The outbox file's record (`tddy-changeset-format`'s `queue_sync_outbox`, JSON) and the batches it
//! holds, both ways. A file that does not read back is an error, never an empty outbox: what it held
//! is what the operator would lose.

use tddy_changeset_api::api::queue_sync_outbox::{
    parse_outbox, render_outbox, PendingSignalValue, PendingSignalWrite, PendingSyncBatch,
    QueueSyncOutboxRecord,
};
use tddy_work_queue_rules::item_signals::{SignalValue, SignalWrite};

use super::outbox::PendingBatch;
use crate::api::state_sync::{RemoteItemSignals, SessionItemRef, StateSyncError};

/// What the outbox file holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(super) struct OutboxState {
    /// The sequence the next batch gets; never goes back, so a restart never reuses one.
    pub next_sequence: u64,
    pub pending: Vec<PendingBatch>,
}

impl Default for OutboxState {
    fn default() -> Self {
        from_record(QueueSyncOutboxRecord::default())
    }
}

pub(super) fn render(state: &OutboxState) -> Result<String, StateSyncError> {
    render_outbox(&to_record(state)).map_err(unreadable)
}

pub(super) fn parse(text: &str) -> Result<OutboxState, StateSyncError> {
    parse_outbox(text).map(from_record).map_err(unreadable)
}

fn unreadable(why: String) -> StateSyncError {
    StateSyncError::Store(format!("the sync outbox does not read: {why}"))
}

fn to_record(state: &OutboxState) -> QueueSyncOutboxRecord {
    QueueSyncOutboxRecord {
        next_sequence: state.next_sequence,
        pending: state.pending.iter().map(record_of).collect(),
    }
}

fn record_of(waiting: &PendingBatch) -> PendingSyncBatch {
    let batch = &waiting.batch;
    PendingSyncBatch {
        queue_daemon_instance_id: waiting.queue_daemon_instance_id.clone(),
        origin_daemon_instance_id: batch.origin_daemon_instance_id.clone(),
        sequence: batch.sequence,
        source: batch.source.clone(),
        queue_owner_session_id: batch.item.queue_owner_session_id.clone(),
        item_id: batch.item.item_id.clone(),
        writes: batch
            .writes
            .iter()
            .map(|write| PendingSignalWrite {
                key: write.key.clone(),
                value: write.value.as_ref().map(|value| PendingSignalValue {
                    text: value.text.clone(),
                    tone: value.tone,
                }),
            })
            .collect(),
    }
}

fn from_record(record: QueueSyncOutboxRecord) -> OutboxState {
    OutboxState {
        next_sequence: record.next_sequence,
        pending: record.pending.into_iter().map(batch_of).collect(),
    }
}

fn batch_of(record: PendingSyncBatch) -> PendingBatch {
    PendingBatch {
        queue_daemon_instance_id: record.queue_daemon_instance_id,
        batch: RemoteItemSignals {
            item: SessionItemRef {
                queue_owner_session_id: record.queue_owner_session_id,
                item_id: record.item_id,
            },
            writes: record
                .writes
                .into_iter()
                .map(|write| SignalWrite {
                    key: write.key,
                    value: write.value.map(|value| SignalValue {
                        text: value.text,
                        tone: value.tone,
                    }),
                })
                .collect(),
            source: record.source,
            origin_daemon_instance_id: record.origin_daemon_instance_id,
            sequence: record.sequence,
        },
    }
}
