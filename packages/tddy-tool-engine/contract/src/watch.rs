//! The vocabulary and limits of session watches, and what one wait for their events asks for.

use serde_json::Value;

/// The kinds a watch can ask for, as the tools take them — `tddy_session_activity`'s `WatchKind`
/// names, which a test there holds to this list.
pub const WATCH_KINDS: [&str; 16] = [
    "question",
    "permission",
    "turn_finished",
    "waiting_for_input",
    "agent_notification",
    "ended",
    // A message a watched session sent (`#activity-wake` 5/5).
    "message",
    // A commit on the project's remote trunk — the orchestrator's own activity, so the one kind a
    // watch of its own session asks for (`#orchestra` 5/9).
    "trunk_commit",
    // A move in the owner's own work queue — its own activity, so a watch of its own session may
    // ask for it (`#workqueue` 8/14).
    "work_queue",
    // A change in a pull request assigned to the owner's queue's items — its own activity, so a
    // watch of its own session may ask for it. Never a wake.
    "github_pr",
    // A tool call of a watched session, as it ends, with its input, (truncated) output and the
    // paths it changed — narrowed by the `activity` filter. Never a wake, and recorded only while
    // a watch asks.
    "activity",
    // A split-repo session's codebase host disconnected, or answers again — the watched session's
    // activity, its own agent told through its self-watch to pause and resume repository work.
    "codebase_connection",
    // A host on the session's hosts roster changed: shutdown scheduled / extended / cancelled,
    // added by hand, started / stopped / unreachable / reachable, a start/stop task ended — its
    // own activity (`#host-roster` 8/10).
    "host",
    // A session's agent left a turn, or came up idle — machine signal for watches and
    // automations, never an operator notification (`#automations` 1/4).
    "became_idle",
    // A session's agent started a turn (`#automations` 1/4).
    "became_active",
    // A target session's hook-log follower stopped receiving its events, or caught up again —
    // matched by every watch of that session, whatever kinds it asks for.
    "hook_relay",
];

/// The most events one wait carries — `tddy_session_activity::session_watches::MAX_EVENTS_PER_ANSWER`,
/// which this crate does not depend on.
pub const MAX_EVENTS_PER_WAIT: usize = 50;

/// What one `WaitSessionWatchEvents` call asks for, once its arguments are read.
// `Eq` fell away with the `activity` filter it carries: a `Value` compares by `PartialEq` only.
#[derive(Debug, Clone, PartialEq)]
pub struct WatchStreamRequest {
    /// The caller's watches to stream, as `CreateSessionWatch` returned them.
    pub watch_ids: Vec<String>,
    /// The `next_ack_seq` of the batch the caller printed; `None` on a stream's first call.
    pub ack_seq: Option<u64>,
    /// The stream the call continues; `None` starts one.
    pub stream_id: Option<String>,
    /// How long to hold the call, at most `MAX_WATCH_WAIT_MS`; `DEFAULT_WATCH_WAIT_MS` when the
    /// call names none.
    pub timeout_ms: u64,
    /// The call returns once it holds this many events, and carries at most this many: from 1 to
    /// [`MAX_EVENTS_PER_WAIT`], 1 when the call names none.
    pub max_events: usize,
    /// How long the call keeps collecting after its first event, while it holds fewer than
    /// `max_events`: at most `MAX_SETTLE_MS`, 0 when the call names none.
    pub settle_ms: u64,
    /// Which kinds this call returns, a subset of what the watches match; every kind when empty.
    pub kinds: Vec<String>,
    /// Which sessions' events this call returns; every session the watches cover when empty.
    pub session_ids: Vec<String>,
    /// The `activity` filter this call narrows its watches' with, as the call named it; `None`
    /// narrows by nothing. The daemon validates it — a `text` that is not a regular expression
    /// refuses the wait.
    pub activity: Option<Value>,
}
