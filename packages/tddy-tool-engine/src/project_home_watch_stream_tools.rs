//! `WaitSessionWatchEvents`: an orchestrator streams its session watches to a process
//! (`#activity-wake` 4/5).
//!
//! An orchestrator calls it directly to wait for what its watches match, and `tddy-tools monitor`
//! calls it in a loop and prints each event as one JSON line, for a native monitor tool (Claude
//! Code's `Monitor`) to turn into notifications. A call waits in a **window**: it returns once it
//! holds `max_events` events (default 1), `settle_ms` after its first event when that is set, as
//! soon as there is a `lost` count or an ended watch to report, or when `timeout_ms` passes (default
//! [`DEFAULT_WATCH_WAIT_MS`], at most [`MAX_WATCH_WAIT_MS`]). It may **pick** by `kinds` and
//! `session_ids`; what it does not pick stays pending. The first call starts a stream and is
//! answered its `stream_id`; each later call presents it with `ack_seq`, the `next_ack_seq` of the
//! batch it printed — a watch's position advances only on that acknowledgement, and only past what
//! was handed. While a stream keeps calling, its watches' events ride on no tool answer and wake
//! nobody.
//!
//! The stream itself is `tddy_session_activity::session_watches`'. That crate sits above this one,
//! so the port speaks in JSON values and plain arguments.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-11-17-session-watch-monitor.md

use serde_json::{json, Value};
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::project_home_tools::tool_def;
use crate::project_home_watch_tools::WATCH_KINDS;
use crate::ToolOutcome;
use tddy_tool_engine_contract::{ToolDef, MAX_EVENTS_PER_WAIT};
use tddy_tool_engine_session_tools::watch_stream_request::{
    request_from, DEFAULT_WATCH_WAIT_MS, MAX_SETTLE_MS, MAX_WATCH_WAIT_MS,
};

pub(crate) use tddy_tool_engine_api::api::project_home_watch::ProjectHomeWatchStreamPort;
pub(crate) use tddy_tool_engine_session_tools::tool_names::{
    LIST_SESSION_WAITS, STOP_SESSION_WAIT, WAIT_SESSION_WATCH_EVENTS,
};

/// The tool's definition.
pub fn project_home_watch_stream_tool_defs() -> Vec<ToolDef> {
    vec![tool_def(
        WAIT_SESSION_WATCH_EVENTS,
        "Wait for what your session watches match — the way to follow your sessions; watches do not wake you unless created with wake_when_idle. A call returns once it holds max_events events (default 1, so the first event returns at once; at most 50, which is also the most it carries), settle_ms after its first event when you set it (to take a burst in one answer), at once when events were lost or a watch ended, or when timeout_ms passes (default 60000 — a minute; at most 1800000). A call held past about two minutes runs in the background as a task, and its answer arrives when it returns. Every answer carries wait_id — the stream's id, your wait's id — and other_wait_ids, the ids of your other pending waits. A call whose window passes with nothing to hand answers stopped with cause timed_out: call again to keep waiting. A wait stopped another way — the operator cancelled it from the web (cancelled_by_user), you stopped it (stopped_by_agent), a newer wait of yours took one of its watches over (replaced, naming in replaced the waits it replaced and the watches it took) — answers stopped at once instead of an error, and that wait is over: start a new one to wait again. Narrow one call with kinds and session_ids: what it does not pick stays pending for a later call — it is neither returned nor acknowledged. Answers stream_id, events, lost, ended and next_ack_seq: pass stream_id and next_ack_seq back on the next call — a watch advances only past what that acknowledges. To be notified mid-turn instead, run `tddy-tools monitor --started-by-me --kinds permission,question --ttl 3600` (or `--watch <watch_id>` to re-attach) under Claude Code's Monitor tool with timeout_ms 1800000; re-arm it with --watch and the watch_id of its first line when it expires. While a stream keeps calling, its watches' events are on no other tool answer and wake nobody; 15 s after its last call they are again.",
        json!({
            "type": "object",
            "properties": {
                "watch_ids": {
                    "type": "array",
                    "items": { "type": "string" },
                    "minItems": 1,
                    "description": "The watches to wait on, as CreateSessionWatch or ListSessionWatches returned them."
                },
                "ack_seq": {
                    "type": "integer",
                    "minimum": 0,
                    "description": "The next_ack_seq of the answer you acted on; omit on a stream's first call."
                },
                "stream_id": {
                    "type": "string",
                    "description": "The stream_id the stream's first call returned; omit to start a stream."
                },
                "timeout_ms": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": MAX_WATCH_WAIT_MS,
                    "default": DEFAULT_WATCH_WAIT_MS,
                    "description": "The window, in milliseconds: how long to wait for max_events. Default 60000 (a minute), at most 1800000 (30 minutes); past about two minutes the call runs in the background and its answer arrives later. 0 answers at once."
                },
                "max_events": {
                    "type": "integer",
                    "minimum": 1,
                    "maximum": MAX_EVENTS_PER_WAIT,
                    "default": 1,
                    "description": "Return once this many events are held, and carry at most this many: from 1 to 50, default 1."
                },
                "settle_ms": {
                    "type": "integer",
                    "minimum": 0,
                    "maximum": MAX_SETTLE_MS,
                    "default": 0,
                    "description": "After the first event, keep collecting this long before returning, unless max_events comes first: at most 5000, default 0 (no settle)."
                },
                "kinds": {
                    "type": "array",
                    "items": { "type": "string", "enum": WATCH_KINDS },
                    "description": "Return only these kinds; default every kind the watches match. Other events stay pending."
                },
                "session_ids": {
                    "type": "array",
                    "items": { "type": "string" },
                    "description": "Return only these sessions' events; default every session the watches cover. Other events stay pending."
                },
                "activity": {
                    "type": "object",
                    "properties": {
                        "tool_names": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Only these tools' calls; default any tool."
                        },
                        "statuses": {
                            "type": "array",
                            "items": { "type": "string", "enum": ["completed", "error"] },
                            "description": "Only calls that ended this way; default either."
                        },
                        "text": {
                            "type": "string",
                            "description": "A regular expression matched, per line, against a call's input and output — e.g. ^REPORT: for a child that reports on stdout. Invalid expressions refuse the wait."
                        },
                        "paths": {
                            "type": "array",
                            "items": { "type": "string" },
                            "description": "Only calls that changed a path starting with one of these prefixes; default any."
                        }
                    },
                    "additionalProperties": false,
                    "description": "Narrows this call's activity events further than the watch's own filter — the two are intersected. What the call does not pick stays pending, so a narrowed wait returns only what it asked for."
                }
            },
            "required": ["watch_ids"],
            "additionalProperties": false
        }),
        ),
        tool_def(
            LIST_SESSION_WAITS,
            "List your pending waits: every WaitSessionWatchEvents stream you hold open, each as { wait_id, watch_ids, session_ids, kinds, started_at_unix_ms, deadline_unix_ms } — what it waits on, since when, and when its current call's window ends. A wait ends when its window passes with nothing to hand (timed_out), when you stop it (StopSessionWait), when the operator cancels it from the web (cancelled_by_user), or when a newer wait of yours takes one of its watches over (replaced); a wait that ended answers stopped on its held call. Takes no arguments.",
            json!({
                "type": "object",
                "properties": {},
                "additionalProperties": false
            }),
        ),
        tool_def(
            STOP_SESSION_WAIT,
            "Stop one of your pending waits by wait_id, as ListSessionWaits listed it: its held call returns at once, answered { wait_id, cause, other_wait_ids } — the cause it ended with (stopped_by_agent) and the ids of your waits still pending. To stop waiting on everything, stop each wait; to wait on a different set, call WaitSessionWatchEvents with the new watch_ids instead — a newer wait takes the shared watches over and says so.",
            json!({
                "type": "object",
                "properties": {
                    "wait_id": {
                        "type": "string",
                        "description": "The wait to stop, as ListSessionWaits listed it."
                    }
                },
                "required": ["wait_id"],
                "additionalProperties": false
            }),
        ),
    ]
}

/// Run one of the watch stream tools for `home`. Bad arguments and the port's refusals come back as
/// an `is_error` outcome saying what to do; the role refusal is the daemon's and happens first.
pub async fn execute_project_home_watch_stream_tool(
    port: &dyn ProjectHomeWatchStreamPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    match run(port, home, tool_name, args_json).await {
        Ok(value) => ToolOutcome::ok(value.to_string()),
        Err(message) => ToolOutcome::err(format!("{tool_name}: {message}")),
    }
}

/// The answer `tool_name` asks the port for, its arguments read from `args_json`.
async fn run(
    port: &dyn ProjectHomeWatchStreamPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> Result<Value, String> {
    let args =
        || serde_json::from_str::<Value>(args_json).map_err(|e| format!("invalid args_json: {e}"));
    match tool_name {
        WAIT_SESSION_WATCH_EVENTS => port.wait_watch_events(home, request_from(&args()?)?).await,
        LIST_SESSION_WAITS => port.list_waits(home).await,
        STOP_SESSION_WAIT => {
            let wait_id = wait_id_argument(&args()?)?;
            port.stop_wait(home, &wait_id).await
        }
        other => Err(format!("not a watch stream tool: {other}")),
    }
}

/// `wait_id`: the wait to stop, as `ListSessionWaits` listed it.
fn wait_id_argument(args: &Value) -> Result<String, String> {
    match args.get("wait_id") {
        Some(Value::String(wait_id)) if !wait_id.is_empty() => Ok(wait_id.clone()),
        _ => Err("wait_id is required: the wait_id ListSessionWaits listed".to_string()),
    }
}
