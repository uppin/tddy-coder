//! The batches waiting for a queue's host (`#queue-truth` 4/12): kept on this daemon's disk until the
//! host acknowledges them, the latest state per (queue, item, key) only.

use std::io::ErrorKind;
use std::path::PathBuf;
use std::sync::{Arc, Mutex};

use tddy_fs_contract::Fs;

use super::outbox_format::{parse, render, OutboxState};
use crate::api::state_sync::{RemoteItemSignals, StateSyncError};

/// A batch waiting for `queue_daemon_instance_id`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingBatch {
    pub queue_daemon_instance_id: String,
    pub batch: RemoteItemSignals,
}

/// The outbox file (`<data>/queue-sync-outbox`), rewritten whole and atomically through the
/// filesystem port on every change. Its JSON record is `tddy-changeset-format`'s (`queue_sync_outbox`).
pub struct SyncOutbox {
    fs: Arc<dyn Fs>,
    path: PathBuf,
    /// One change at a time: every change reads the file, edits it and writes it back.
    changing: Mutex<()>,
}

impl SyncOutbox {
    /// The outbox at `path`, with whatever a previous run left in it. A file that does not read
    /// back is an error — what it held is not thrown away.
    pub fn open(fs: Arc<dyn Fs>, path: impl Into<PathBuf>) -> Result<Self, StateSyncError> {
        let outbox = Self {
            fs,
            path: path.into(),
            changing: Mutex::new(()),
        };
        outbox.load()?;
        Ok(outbox)
    }

    /// The sequence the next batch this daemon sends takes. It only rises, across restarts: the
    /// queue's host applies each (origin, sequence) once.
    pub fn next_sequence(&self) -> Result<u64, StateSyncError> {
        Ok(self.load()?.next_sequence)
    }

    /// Keep `batch` for `queue_daemon_instance_id`. A write to a (queue, item, key) already
    /// waiting replaces the waiting one: only the latest state is delivered.
    pub fn enqueue(
        &self,
        queue_daemon_instance_id: &str,
        batch: RemoteItemSignals,
    ) -> Result<(), StateSyncError> {
        self.change(|state| {
            for waiting in &mut state.pending {
                let same_item = waiting.queue_daemon_instance_id == queue_daemon_instance_id
                    && waiting.batch.item == batch.item;
                if same_item {
                    waiting
                        .batch
                        .writes
                        .retain(|old| batch.writes.iter().all(|new| new.key != old.key));
                }
            }
            state
                .pending
                .retain(|waiting| !waiting.batch.writes.is_empty());
            state.next_sequence = state.next_sequence.max(batch.sequence + 1);
            state.pending.push(PendingBatch {
                queue_daemon_instance_id: queue_daemon_instance_id.to_string(),
                batch,
            });
        })
    }

    /// What waits, oldest first.
    pub fn pending(&self) -> Result<Vec<PendingBatch>, StateSyncError> {
        Ok(self.load()?.pending)
    }

    /// Forget the batch `origin_daemon_instance_id` sent as `sequence`: its host applied it.
    pub fn acknowledge(
        &self,
        origin_daemon_instance_id: &str,
        sequence: u64,
    ) -> Result<(), StateSyncError> {
        self.change(|state| {
            state.pending.retain(|waiting| {
                waiting.batch.origin_daemon_instance_id != origin_daemon_instance_id
                    || waiting.batch.sequence != sequence
            })
        })
    }

    fn change(&self, edit: impl FnOnce(&mut OutboxState)) -> Result<(), StateSyncError> {
        let _changing = self.changing.lock().unwrap_or_else(|p| p.into_inner());
        let mut state = self.load()?;
        edit(&mut state);
        self.store(&state)
    }

    fn load(&self) -> Result<OutboxState, StateSyncError> {
        match self.fs.read_to_string(&self.path) {
            Ok(text) => parse(&text),
            Err(e) if e.kind() == ErrorKind::NotFound => Ok(OutboxState::default()),
            Err(e) => Err(io_error(&self.path, e)),
        }
    }

    fn store(&self, state: &OutboxState) -> Result<(), StateSyncError> {
        if let Some(dir) = self.path.parent() {
            self.fs.create_dir_all(dir).map_err(|e| io_error(dir, e))?;
        }
        let text = render(state)?;
        self.fs
            .write_atomic(&self.path, text.as_bytes(), None)
            .map_err(|e| io_error(&self.path, e))
    }
}

fn io_error(path: &std::path::Path, error: std::io::Error) -> StateSyncError {
    StateSyncError::Store(format!("the sync outbox {}: {error}", path.display()))
}
