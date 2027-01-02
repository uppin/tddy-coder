//! `work_item_open_pr` (`#queue-truth` 3/12): open a work item's pull request through the queue and
//! assign it to the item in the same call. An owner tool.

use serde_json::json;

use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_def::tool_def;

pub const WORK_ITEM_OPEN_PR: &str = "work_item_open_pr";

/// The tool, as the list the other tool families keep.
pub const WORK_ITEM_OPEN_PR_TOOL_NAMES: [&str; 1] = [WORK_ITEM_OPEN_PR];

/// Its definition, as the list the other tool families keep.
pub fn work_item_open_pr_tool_defs() -> Vec<ToolDef> {
    vec![work_item_open_pr_tool_def()]
}

/// Its definition. An owner tool: `work_queue_tools_offered_to` offers it to the queue's owner.
pub fn work_item_open_pr_tool_def() -> ToolDef {
    tool_def(
        WORK_ITEM_OPEN_PR,
        "Open a work item's pull request from its branch and assign it to the item. The base is the item's line parent's branch (the trunk for a root item) unless `base` is given; the title and body are the item's unless given. Refused, with nothing opened on GitHub, when the item already has a pull request or records no pushed branch.",
        json!({
            "type": "object",
            "properties": {
                "item_id": { "type": "string", "description": "The work item (id as work_queue_status lists it)." },
                "base": { "type": "string", "description": "The pull request's base branch; the item's line parent's branch, or the trunk, when omitted." },
                "title": { "type": "string", "description": "The pull request's title; the item's title when omitted." },
                "body": { "type": "string", "description": "The pull request's body; the item's description when omitted." },
                "draft": { "type": "boolean", "description": "Open it as a draft (default true)." },
                TARGET_DAEMON_INSTANCE_ID: {
                    "type": "string",
                    "description": "The host that holds the queue, as work_queue_list reports it; empty for this host."
                },
                "queue_id": {
                    "type": "string",
                    "description": "The work queue — the id of the session that owns it. The calling session's own queue when omitted."
                },
            },
            "required": ["item_id"],
        }),
    )
}
