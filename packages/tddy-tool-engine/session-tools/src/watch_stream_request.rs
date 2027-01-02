//! What a `WaitSessionWatchEvents` call asks for, read from its arguments, and the limits on it.

use serde_json::Value;
use tddy_tool_engine_contract::{WatchStreamRequest, MAX_EVENTS_PER_WAIT, WATCH_KINDS};

/// How long a wait is held when the call names no `timeout_ms`: a minute.
pub const DEFAULT_WATCH_WAIT_MS: u64 = 60_000;

/// The longest a wait may be held: 30 minutes, as long as Claude Code's `Monitor` runs one command.
/// A tool call held past about two minutes is moved by Claude Code to the background as a task,
/// whose result arrives later as a notification — so a hold past ~120 s does not block the agent,
/// and the answer still comes back whole. Over LiveKit the call is clamped further, to the remote
/// block ceiling (`tddy_session_tool_client::MAX_REMOTE_BLOCK_MS`), which guards against a peer
/// that died mid-call.
pub const MAX_WATCH_WAIT_MS: u64 = 1_800_000;

/// The longest `settle_ms` a wait may name: 5 s.
pub const MAX_SETTLE_MS: u64 = 5_000;

/// What a call asks for, read from its parsed arguments — the same read
/// `execute_project_home_watch_stream_tool` makes, for a daemon serving a call it has already
/// routed itself (the inbox watch of a session that is not an orchestrator, `#activity-wake` 5/5).
pub fn request_from(args: &Value) -> Result<WatchStreamRequest, String> {
    Ok(WatchStreamRequest {
        watch_ids: watch_ids_argument(args)?,
        ack_seq: ack_seq_argument(args)?,
        stream_id: stream_id_argument(args)?,
        timeout_ms: timeout_argument(args)?,
        max_events: max_events_argument(args)?,
        settle_ms: settle_argument(args)?,
        kinds: kinds_argument(args)?,
        session_ids: session_ids_argument(args)?,
        activity: activity_argument(args)?,
    })
}

/// `activity`: the call's activity filter, as the call named it; absent, none.
fn activity_argument(args: &Value) -> Result<Option<Value>, String> {
    match args.get("activity") {
        None | Some(Value::Null) => Ok(None),
        Some(value @ Value::Object(_)) => Ok(Some(value.clone())),
        Some(other) => Err(format!(
            "activity must be an object of filters (tool_names, statuses, text, paths), not {other}"
        )),
    }
}

/// `watch_ids`: the watches to stream, as `CreateSessionWatch` returned them; at least one.
fn watch_ids_argument(args: &Value) -> Result<Vec<String>, String> {
    match args.get("watch_ids") {
        Some(Value::Array(ids)) if !ids.is_empty() => ids
            .iter()
            .map(|id| {
                id.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("watch_ids must name watches, not {id}"))
            })
            .collect(),
        Some(Value::Array(_)) => Err(
            "name at least one watch_id: the watch_id CreateSessionWatch or ListSessionWatches returned"
                .to_string(),
        ),
        None | Some(Value::Null) => Err(
            "watch_ids is required: the watch_id CreateSessionWatch or ListSessionWatches returned"
                .to_string(),
        ),
        Some(other) => Err(format!("watch_ids must name watches, not {other}")),
    }
}

/// `ack_seq`: the `next_ack_seq` of the batch the caller printed; absent on a first call.
fn ack_seq_argument(args: &Value) -> Result<Option<u64>, String> {
    match args.get("ack_seq") {
        None | Some(Value::Null) => Ok(None),
        Some(ack) => ack
            .as_u64()
            .map(Some)
            .ok_or_else(|| format!("ack_seq must be a whole log position, not {ack}")),
    }
}

/// `stream_id`: the stream the call continues; absent starts one.
fn stream_id_argument(args: &Value) -> Result<Option<String>, String> {
    match args.get("stream_id") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(stream_id)) if !stream_id.is_empty() => Ok(Some(stream_id.clone())),
        Some(other) => Err(format!(
            "stream_id must be the stream_id a stream's first call returned, not {other}"
        )),
    }
}

/// `timeout_ms`: how long to hold the call, at most [`MAX_WATCH_WAIT_MS`]; absent,
/// [`DEFAULT_WATCH_WAIT_MS`].
fn timeout_argument(args: &Value) -> Result<u64, String> {
    match args.get("timeout_ms") {
        None | Some(Value::Null) => Ok(DEFAULT_WATCH_WAIT_MS),
        Some(timeout) => {
            let Some(timeout_ms) = timeout.as_u64() else {
                return Err(format!(
                    "timeout_ms must be a whole number of milliseconds, not {timeout}"
                ));
            };
            if timeout_ms > MAX_WATCH_WAIT_MS {
                return Err(format!(
                    "timeout_ms must be at most {MAX_WATCH_WAIT_MS} (30 minutes), not {timeout_ms}"
                ));
            }
            Ok(timeout_ms)
        }
    }
}

/// `max_events`: from 1 to [`MAX_EVENTS_PER_WAIT`]; absent, 1.
fn max_events_argument(args: &Value) -> Result<usize, String> {
    match args.get("max_events") {
        None | Some(Value::Null) => Ok(1),
        Some(count) => count
            .as_u64()
            .and_then(|count| usize::try_from(count).ok())
            .filter(|count| (1..=MAX_EVENTS_PER_WAIT).contains(count))
            .ok_or_else(|| {
                format!("max_events must be a whole number from 1 to {MAX_EVENTS_PER_WAIT}, not {count}")
            }),
    }
}

/// `settle_ms`: at most [`MAX_SETTLE_MS`]; absent, 0.
fn settle_argument(args: &Value) -> Result<u64, String> {
    match args.get("settle_ms") {
        None | Some(Value::Null) => Ok(0),
        Some(settle) => settle
            .as_u64()
            .filter(|settle_ms| *settle_ms <= MAX_SETTLE_MS)
            .ok_or_else(|| {
                format!("settle_ms must be a whole number of milliseconds, at most {MAX_SETTLE_MS}, not {settle}")
            }),
    }
}

/// `kinds`: watch kinds, by name; absent, every kind.
fn kinds_argument(args: &Value) -> Result<Vec<String>, String> {
    match args.get("kinds") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(kinds)) => kinds
            .iter()
            .map(|kind| {
                kind.as_str()
                    .filter(|name| WATCH_KINDS.contains(name))
                    .map(str::to_string)
                    .ok_or_else(|| {
                        format!("unknown kind {kind}: kinds are {}", WATCH_KINDS.join(", "))
                    })
            })
            .collect(),
        Some(other) => Err(format!("kinds must name kinds, not {other}")),
    }
}

/// `session_ids`: session ids; absent, every session the watches cover.
fn session_ids_argument(args: &Value) -> Result<Vec<String>, String> {
    let refuse = |what: &Value| format!("session_ids must name sessions, not {what}");
    match args.get("session_ids") {
        None | Some(Value::Null) => Ok(Vec::new()),
        Some(Value::Array(ids)) => ids
            .iter()
            .map(|id| id.as_str().map(str::to_string).ok_or_else(|| refuse(id)))
            .collect(),
        Some(other) => Err(refuse(other)),
    }
}
