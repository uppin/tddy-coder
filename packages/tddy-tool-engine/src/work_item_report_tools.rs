//! `work_item_report` (`#queue-truth` 11/12): a session reports its progress to **its own** work
//! item — a status line, a note, toned badges — instead of a message to its orchestrator. Offered to
//! a session an item addresses, for that item only (`work_queue_access::may_report_to`).

use serde::Deserialize;
use serde_json::json;

use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_def::tool_def;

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

/// The arguments of a `work_item_report` call, as the daemon reads them to route it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct ReportCallArgs {
    pub queue_id: Option<String>,
    pub item_id: Option<String>,
    pub daemon_instance_id: Option<String>,
    pub status: Option<String>,
    pub note: Option<String>,
    pub badges: Vec<ReportBadgeArg>,
}

/// `args_json` as the arguments of a `work_item_report` call.
pub fn parse_report_call_args(args_json: &str) -> Result<ReportCallArgs, String> {
    serde_json::from_str(args_json)
        .map_err(|e| format!("{WORK_ITEM_REPORT}: the arguments are not readable: {e}"))
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_call_is_read_into_its_queue_host_and_report() {
        let parsed = parse_report_call_args(
            r#"{"queue_id":"owner","item_id":"n1","daemon_instance_id":"host-a","status":"red","badges":[{"key":"phase","text":"red","tone":"warning"}]}"#,
        );

        assert_eq!(
            parsed,
            Ok(ReportCallArgs {
                queue_id: Some("owner".to_string()),
                item_id: Some("n1".to_string()),
                daemon_instance_id: Some("host-a".to_string()),
                status: Some("red".to_string()),
                note: None,
                badges: vec![ReportBadgeArg {
                    key: "phase".to_string(),
                    text: "red".to_string(),
                    tone: Some("warning".to_string()),
                }],
            })
        );
    }

    #[test]
    fn arguments_that_are_not_json_are_refused_naming_the_tool() {
        let refused = parse_report_call_args("not json").unwrap_err();

        assert!(refused.starts_with("work_item_report:"), "{refused}");
    }
}
