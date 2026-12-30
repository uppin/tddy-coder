//! What the session room reads from `agent-activity.jsonl` each tick, and what it broadcasts on
//! `session.activity`.
//!
//! The room broadcasts each new call to the room's mirrors (`tddy-session-sync`,
//! `tddy-session-agents`), which read only a call's id, status and tick (`activity_seq`). A call's
//! input and result can be tens of KiB (a `Bash` output, a file read), and a broadcast is refused
//! past [`tddy_livekit::broadcast::MAX_BROADCAST_PAYLOAD_BYTES`] — a refused frame is a sequence gap
//! that costs the mirror a full reconcile. So the frame carries everything but the bodies, and is
//! made to fit. The web Activity pane gets the bodies over the chunked `StreamSessionActivity`
//! stream, not from here.

use std::collections::HashMap;
use std::io;
use std::path::{Path, PathBuf};

use prost::Message as _;
use tddy_changeset_api::api::agent_activity::AgentActivityRecord;

/// The `session.activity` broadcast of `record`, encoded: every field but `input` and `result`,
/// with `changed_paths` trimmed from the end until the frame is at most `limit` bytes.
#[must_use]
pub fn activity_frame(record: AgentActivityRecord, limit: usize) -> Vec<u8> {
    let mut proto = tddy_service_interface::proto::activity::AgentActivityRecord::from(record);
    proto.input = None;
    proto.result = None;
    let mut encoded = proto.encode_to_vec();
    while encoded.len() > limit && !proto.changed_paths.is_empty() {
        let len = proto.changed_paths.len();
        let remove = if len <= 4 { 1 } else { len / 2 };
        proto.changed_paths.truncate(len - remove);
        encoded = proto.encode_to_vec();
    }
    encoded
}

/// A reader of a session's `agent-activity.jsonl` that returns only what was appended since its
/// last read.
#[derive(Debug)]
pub struct ActivityTail {
    log: PathBuf,
    /// Where the next read starts: the end of the last complete row read.
    offset: u64,
    /// The calls coalesced from everything read so far, oldest first.
    calls: Vec<AgentActivityRecord>,
}

impl ActivityTail {
    /// A tail of `session_dir`'s activity log, starting at its beginning.
    #[must_use]
    pub fn of_session(session_dir: &Path) -> Self {
        Self {
            log: session_dir.join(tddy_changeset_api::api::agent_activity::AGENT_ACTIVITY_FILENAME),
            offset: 0,
            calls: Vec::new(),
        }
    }

    /// The calls whose rows were appended since the last read, coalesced by `call_id` (latest row
    /// wins, first-seen order). A missing log reads as nothing; a log shorter than the last read
    /// (truncated) is read again from its start; a trailing row without its newline is left for the
    /// next read.
    pub fn read_new(
        &mut self,
        fs: &dyn tddy_fs_contract::Fs,
    ) -> io::Result<Vec<AgentActivityRecord>> {
        if !fs.exists(&self.log) {
            return Ok(Vec::new());
        }
        let len = fs.metadata(&self.log)?.len;
        if len < self.offset {
            self.offset = 0;
        }
        let bytes = fs.read_from(&self.log, self.offset)?;
        let Some(last_newline) = bytes.iter().rposition(|&b| b == b'\n') else {
            return Ok(Vec::new());
        };
        let complete_len = last_newline + 1;
        self.offset += complete_len as u64;
        let complete = &bytes[..complete_len];
        let text = String::from_utf8_lossy(complete);

        let mut order: Vec<String> = Vec::new();
        let mut by_call: HashMap<String, AgentActivityRecord> = HashMap::new();
        for line in text.lines() {
            let trimmed = line.trim();
            if trimmed.is_empty() {
                continue;
            }
            match serde_json::from_str::<AgentActivityRecord>(trimmed) {
                Ok(record) => match by_call.get_mut(&record.call_id) {
                    Some(existing) => {
                        *existing =
                            tddy_changeset_api::api::agent_activity::superseded(existing, record);
                    }
                    None => {
                        order.push(record.call_id.clone());
                        by_call.insert(record.call_id.clone(), record);
                    }
                },
                Err(e) => {
                    log::warn!(
                        "agent_activity: skipping malformed line in {}: {}",
                        self.log.display(),
                        e
                    );
                }
            }
        }

        Ok(order
            .into_iter()
            .filter_map(|call_id| by_call.remove(&call_id))
            .collect())
    }

    /// Every call read so far, coalesced: a newer row supersedes its call's stored row in place,
    /// a new call is appended, and the oldest calls fall off past
    /// [`tddy_changeset_api::api::agent_activity::AGENT_ACTIVITY_READ_CAP`].
    pub fn read_coalesced(
        &mut self,
        fs: &dyn tddy_fs_contract::Fs,
    ) -> io::Result<Vec<AgentActivityRecord>> {
        let batch = self.read_new(fs)?;
        for record in batch {
            match self.calls.iter_mut().find(|r| r.call_id == record.call_id) {
                Some(existing) => {
                    *existing =
                        tddy_changeset_api::api::agent_activity::superseded(existing, record);
                }
                None => self.calls.push(record),
            }
        }
        let excess = self
            .calls
            .len()
            .saturating_sub(tddy_changeset_api::api::agent_activity::AGENT_ACTIVITY_READ_CAP);
        if excess > 0 {
            self.calls.drain(..excess);
        }
        Ok(self.calls.clone())
    }
}
