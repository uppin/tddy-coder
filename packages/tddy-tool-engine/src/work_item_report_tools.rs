//! `work_item_report` (`#queue-truth` 11/12): a session reports its progress to **its own** work
//! item — a status line, a note, toned badges — instead of a message to its orchestrator. Offered to
//! a session an item addresses, for that item only (`work_queue_access::may_report_to`).

use serde::Deserialize;
use serde_json::json;

use crate::catalog::ToolDef;
use crate::project_home_tools::{tool_def, TARGET_DAEMON_INSTANCE_ID};

pub const WORK_ITEM_REPORT: &str = "work_item_report";

/// The one tool, as the list the other tool families keep.
pub const WORK_ITEM_REPORT_TOOL_NAMES: [&str; 1] = [WORK_ITEM_REPORT];

/// One badge a report sets, as the tool names it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReportBadgeArg {
    pub key: String,
    /// Empty clears the badge.
    pub text: String,
    pub tone: Option<String>,
}

/// The definition, as the list the other tool families keep.
pub fn work_item_report_tool_defs() -> Vec<ToolDef> {
    vec![work_item_report_tool_def()]
}

/// Its definition. Offered to a session an item addresses, and to an owner (which may itself work
/// an item of another queue); `may_report_to` limits either to the item that addresses the caller.
pub fn work_item_report_tool_def() -> ToolDef {
    tool_def(
        WORK_ITEM_REPORT,
        "Report your progress to the work item your session works on: a short status, a note for the item's change log, and badges (each text at most 80 characters). Refused for any other item. Answers once the queue's host has it, or fails naming why.",
        json!({
            "type": "object",
            "properties": {
                "item_id": { "type": "string", "description": "Your work item." },
                "queue_id": { "type": "string", "description": "The work queue — the id of the session that owns it." },
                TARGET_DAEMON_INSTANCE_ID: { "type": "string", "description": "The host that holds the queue; empty for this host." },
                "status": { "type": "string", "description": "One line: where the work is." },
                "note": { "type": "string", "description": "A note kept in the item's change log." },
                "badges": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "properties": {
                            "key": { "type": "string" },
                            "text": { "type": "string", "description": "Empty clears the badge." },
                            "tone": { "type": "string", "enum": ["info", "success", "warning", "danger"] }
                        },
                        "required": ["key", "text"]
                    }
                }
            },
            "required": ["item_id", "queue_id"]
        }),
    )
}
