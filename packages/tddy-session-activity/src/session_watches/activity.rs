//! The `activity` watch kind: a session's activity items — every tool call as it starts and as it
//! completes — as watch events, narrowed by an optional [`ActivityFilter`].
//!
//! Contract only: the shapes the watch tools, the matcher and the relay share. The matching and
//! the truncation are not implemented yet.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions

use serde::{Deserialize, Serialize};
use tddy_changeset::agent_activity::AgentActivityRecord;

/// The most bytes of a call's input, and of its output, one activity event carries. The whole call
/// stays readable through `ReadSessionTranscript` by its `call_id`.
pub const ACTIVITY_TEXT_MAX_BYTES: usize = 4096;

/// A call's status as an activity event reports it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum ActivityStatus {
    Running,
    Completed,
    Error,
}

impl ActivityStatus {
    /// The status named `name` (`running`, `completed`, `error`), or `None`.
    pub fn parse(name: &str) -> Option<Self> {
        let _ = name;
        // TODO: implement the activity watch kind.
        None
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
    /// The call's result or error as text; empty while running. At most
    /// [`ACTIVITY_TEXT_MAX_BYTES`].
    pub output: String,
    /// Whether `input` or `output` was cut to fit.
    pub truncated: bool,
    /// The paths an edit or write call changed, as its input names them.
    pub changed_paths: Vec<String>,
}

impl ActivityItemNotice {
    /// The notice for one row of a session's `agent-activity.jsonl`.
    pub fn of_record(record: &AgentActivityRecord) -> Self {
        // TODO: implement the activity watch kind.
        Self {
            call_id: record.call_id.clone(),
            tool_name: String::new(),
            status: ActivityStatus::Running,
            input: String::new(),
            output: String::new(),
            truncated: false,
            changed_paths: Vec::new(),
        }
    }
}

/// Which activity items a watch, or one wait on it, matches. Every field narrows; an empty filter
/// matches everything.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ActivityFilter {
    /// Tool names, matched exactly; empty for any tool.
    #[serde(default)]
    pub tool_names: Vec<String>,
    /// Statuses; empty for any.
    #[serde(default)]
    pub statuses: Vec<ActivityStatus>,
    /// A regular expression matched, per line, against the input and the output (`^REPORT:`).
    #[serde(default)]
    pub text: Option<String>,
    /// Path prefixes, at least one of which a changed path must start with; empty for any.
    #[serde(default)]
    pub paths: Vec<String>,
}

/// Why an [`ActivityFilter`] was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ActivityFilterRefusal {
    /// `text` is not a valid regular expression; the message names where.
    InvalidText(String),
    /// A status no call has.
    UnknownStatus(String),
}

impl ActivityFilter {
    /// The filter checked: its `text` compiles. A refused filter creates no watch.
    pub fn validated(self) -> Result<Self, ActivityFilterRefusal> {
        // TODO: implement the activity watch kind.
        Ok(self)
    }

    /// Whether `item` passes every field of this filter.
    pub fn matches(&self, item: &ActivityItemNotice) -> bool {
        let _ = item;
        // TODO: implement the activity watch kind.
        false
    }
}
