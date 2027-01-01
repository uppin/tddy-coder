//! The record a daemon keeps of the item state waiting for a work queue on another daemon
//! (`#queue-truth` 4/12): the batches not yet acknowledged by the queue's host, and the sequence the
//! next one takes. Stored as JSON at `<data>/queue-sync-outbox.json`.
//!
//! The values are plain data; what they mean and how they are delivered is the work queue's
//! (`tddy-work-queue`'s `SyncOutbox`), which reads and writes the file through the filesystem port.

use serde::{Deserialize, Serialize};

use crate::changeset::BadgeTone;

/// Everything the outbox file holds.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct QueueSyncOutboxRecord {
    /// The sequence the next batch takes. It only rises, so a restart never reuses one.
    pub next_sequence: u64,
    /// The batches waiting, oldest first.
    #[serde(default)]
    pub pending: Vec<PendingSyncBatch>,
}

impl Default for QueueSyncOutboxRecord {
    fn default() -> Self {
        Self {
            next_sequence: 1,
            pending: Vec::new(),
        }
    }
}

/// One batch of signal writes for an item, waiting for the daemon that holds its queue.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingSyncBatch {
    /// The daemon holding the queue.
    pub queue_daemon_instance_id: String,
    /// The daemon that sent the batch (this one), and the sequence it sent it under.
    pub origin_daemon_instance_id: String,
    pub sequence: u64,
    /// The source that wrote (`session-lifecycle`, ...).
    pub source: String,
    /// The queue, named by its owner session, and the item in it.
    pub queue_owner_session_id: String,
    pub item_id: String,
    pub writes: Vec<PendingSignalWrite>,
}

/// One signal write of a batch.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingSignalWrite {
    pub key: String,
    /// What the signal becomes; absent clears it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub value: Option<PendingSignalValue>,
}

/// A signal's text and tone.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PendingSignalValue {
    pub text: String,
    pub tone: BadgeTone,
}

/// The record the file's `text` holds; an error names what does not read.
pub fn parse_outbox(text: &str) -> Result<QueueSyncOutboxRecord, String> {
    serde_json::from_str(text).map_err(|error| error.to_string())
}

/// The file's text for `record`.
pub fn render_outbox(record: &QueueSyncOutboxRecord) -> Result<String, String> {
    serde_json::to_string_pretty(record).map_err(|error| error.to_string())
}
