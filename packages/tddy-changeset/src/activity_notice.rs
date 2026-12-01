//! The notice one ended tool call becomes, as a watch event and a relayed record carry it.
//!
//! Split from `agent_activity` by `docs/dev/changesets/2026-11-30-watch-any-activity.md`'s file
//! gate: the log and the notice are one domain, and the notice is what the session-notification
//! kernel (which cannot carry the log's write side) names.
//!
//! The paths are re-exported from [`crate::agent_activity`], where they were first contracted.

use serde::{Deserialize, Serialize};

use super::agent_activity::{AgentActivityRecord, STATUS_COMPLETED, STATUS_ERROR};

/// The most bytes of a call's input, and of its output, one activity event carries. The whole call
/// stays readable through `ReadSessionTranscript` by its `call_id`.
pub const ACTIVITY_TEXT_MAX_BYTES: usize = 4096;

/// A call's status as an activity event reports it. A call is reported once, when it ends, so
/// there is no `running`: a call that has not ended has published nothing.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStatus {
    Completed,
    Error,
}

impl ActivityStatus {
    /// The status named `name` (`completed`, `error`), or `None` — the names the watch tools take.
    pub fn parse(name: &str) -> Option<Self> {
        match name {
            "completed" => Some(Self::Completed),
            "error" => Some(Self::Error),
            _ => None,
        }
    }

    /// The status a call's recorded `status` wire string names, or `None` for a call that has not
    /// ended — a `running` row is not a call's end, and reports no event.
    pub fn of_recorded(recorded: &str) -> Option<Self> {
        match recorded {
            STATUS_COMPLETED => Some(Self::Completed),
            STATUS_ERROR => Some(Self::Error),
            _ => None,
        }
    }
}

/// One activity item, as a watch event and a relayed record carry it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityItemNotice {
    pub call_id: String,
    pub tool_name: String,
    pub status: ActivityStatus,
    /// The call's input as text: a shell call's command, otherwise its JSON. At most
    /// [`ACTIVITY_TEXT_MAX_BYTES`].
    pub input: String,
    /// The call's result or error as text. At most [`ACTIVITY_TEXT_MAX_BYTES`].
    pub output: String,
    /// Whether `input` or `output` was cut to fit.
    pub truncated: bool,
    /// The paths an edit or write call changed, as its input names them.
    pub changed_paths: Vec<String>,
}

/// The tools whose input is one shell command, named by their `command` field. The set is closed:
/// a tool outside it carries its input as its JSON, whatever its name.
fn is_a_shell_tool(tool_name: &str) -> bool {
    matches!(tool_name, "Bash" | "Shell")
}

/// The call's input as text: a shell call's `command`, otherwise its input as compact JSON.
fn activity_input_text(tool_name: &str, input: &serde_json::Value) -> String {
    if is_a_shell_tool(tool_name) {
        if let Some(command) = input.get("command").and_then(serde_json::Value::as_str) {
            return command.to_string();
        }
    }
    activity_compact_json(input)
}

/// The call's output as text: a string result verbatim, a `null` as empty, anything else as
/// compact JSON.
fn activity_result_text(result: &serde_json::Value) -> String {
    match result {
        serde_json::Value::Null => String::new(),
        serde_json::Value::String(text) => text.clone(),
        other => activity_compact_json(other),
    }
}

fn activity_compact_json(value: &serde_json::Value) -> String {
    serde_json::to_string(value).unwrap_or_else(|_| value.to_string())
}

/// `text` cut to at most `max_bytes` bytes, on a character boundary — never mid-character.
pub fn cut_on_a_char_boundary(text: &str, max_bytes: usize) -> (&str, bool) {
    if text.len() <= max_bytes {
        return (text, false);
    }
    let mut end = max_bytes;
    while !text.is_char_boundary(end) {
        end -= 1;
    }
    (&text[..end], true)
}

impl ActivityItemNotice {
    /// The notice for one row of a session's `agent-activity.jsonl`: `None` for a call that has
    /// not ended — a `running` row reports no event, per one event per call.
    pub fn of_record(record: &AgentActivityRecord) -> Option<Self> {
        let status = ActivityStatus::of_recorded(&record.status)?;
        let output = if status == ActivityStatus::Error {
            record.error_message.clone()
        } else {
            activity_result_text(&record.result)
        };
        let input_text = activity_input_text(&record.tool_name, &record.input);
        let (input, input_truncated) = cut_on_a_char_boundary(&input_text, ACTIVITY_TEXT_MAX_BYTES);
        let (output, output_truncated) = cut_on_a_char_boundary(&output, ACTIVITY_TEXT_MAX_BYTES);
        Some(Self {
            call_id: record.call_id.clone(),
            tool_name: record.tool_name.clone(),
            status,
            input: input.to_string(),
            output: output.to_string(),
            truncated: input_truncated || output_truncated,
            changed_paths: record.changed_paths.clone(),
        })
    }
}
