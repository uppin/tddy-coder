//! `work_item_report` (`#queue-truth` 11/12): a session reports its progress to **its own** work
//! item — a status line, a note, toned badges — instead of a message to its orchestrator. Offered to
//! a session an item addresses, for that item only (`work_queue_access::may_report_to`).

use serde_json::json;

use crate::catalog::ToolDef;
use crate::project_home_tools::{tool_def, TARGET_DAEMON_INSTANCE_ID};

pub const WORK_ITEM_REPORT: &str = "work_item_report";

/// Its definition. Not offered until green wires its handler (`TODO(session-reports)`).
pub fn work_item_report_tool_def() -> ToolDef {
    tool_def(
        WORK_ITEM_REPORT,
        "Report your progress to the work item your session works on: a short status, a note for the item's change log, and badges. Answers once the queue's host has it, or fails naming why.",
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
