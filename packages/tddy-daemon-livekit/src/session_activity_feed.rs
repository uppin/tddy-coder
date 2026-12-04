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

use std::io;
use std::path::{Path, PathBuf};

use tddy_core::agent_activity::AgentActivityRecord;

/// The `session.activity` broadcast of `record`, encoded: every field but `input` and `result`,
/// with `changed_paths` trimmed from the end until the frame is at most `limit` bytes.
#[must_use]
pub fn activity_frame(record: AgentActivityRecord, limit: usize) -> Vec<u8> {
    // TODO(activity-frame): implement — drop the bodies, trim changed_paths to fit `limit`.
    use prost::Message as _;
    let _ = limit;
    tddy_service::agent_activity_to_proto(record).encode_to_vec()
}

/// A reader of a session's `agent-activity.jsonl` that returns only what was appended since its
/// last read.
#[derive(Debug)]
pub struct ActivityTail {
    log: PathBuf,
    /// Where the next read starts: the end of the last complete row read.
    offset: u64,
}

impl ActivityTail {
    /// A tail of `session_dir`'s activity log, starting at its beginning.
    #[must_use]
    pub fn of_session(session_dir: &Path) -> Self {
        Self {
            log: session_dir.join(tddy_core::agent_activity::AGENT_ACTIVITY_FILENAME),
            offset: 0,
        }
    }

    /// The calls whose rows were appended since the last read, coalesced by `call_id` (latest row
    /// wins, first-seen order). A missing log reads as nothing; a log shorter than the last read
    /// (truncated) is read again from its start; a trailing row without its newline is left for the
    /// next read.
    pub fn read_new(&mut self, fs: &dyn tddy_fs::Fs) -> io::Result<Vec<AgentActivityRecord>> {
        // TODO(activity-frame): implement — read from `self.offset` with `Fs::read_from`.
        let _ = self.offset;
        if !fs.exists(&self.log) {
            return Ok(Vec::new());
        }
        let session_dir = self.log.parent().unwrap_or_else(|| Path::new("."));
        tddy_core::agent_activity::read_agent_activity_on(fs, session_dir)
    }
}
