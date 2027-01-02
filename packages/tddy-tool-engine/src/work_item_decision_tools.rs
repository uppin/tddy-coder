//! `work_item_ask_operator` and `work_item_withdraw_question` (`#queue-truth` 9/12): the queue's
//! owner puts a question — with options and a recommendation — to the operator about an item, and
//! takes it back. The operator answers in the queue view. Owner tools.

use serde::Deserialize;
use serde_json::json;

use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::target_host::TARGET_DAEMON_INSTANCE_ID;
use tddy_tool_engine_session_tools::tool_def::tool_def;

pub const WORK_ITEM_ASK_OPERATOR: &str = "work_item_ask_operator";
pub const WORK_ITEM_WITHDRAW_QUESTION: &str = "work_item_withdraw_question";

/// The two tools, in the order they are advertised.
pub const WORK_ITEM_DECISION_TOOL_NAMES: [&str; 2] =
    [WORK_ITEM_ASK_OPERATOR, WORK_ITEM_WITHDRAW_QUESTION];

/// One answer the operator may choose, as the tool names it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
#[serde(default)]
pub struct QuestionOptionArg {
    pub id: String,
    pub label: String,
    pub detail: String,
}

/// The two definitions, as the list the other tool families keep.
pub fn work_item_decision_tool_defs() -> Vec<ToolDef> {
    vec![ask_operator_tool_def(), withdraw_question_tool_def()]
}

fn ask_operator_tool_def() -> ToolDef {
    tool_def(
        WORK_ITEM_ASK_OPERATOR,
        "Put a question to the operator about a work item, with the options they may choose and the one you recommend. The item shows `waiting on you` in the queue view until the operator answers there (or you withdraw the question); the answer wakes you with an attention activity naming the option chosen, stays on the item, and is appended to the item's pull request under `## Decisions`. Asking again replaces an open question.",
        json!({
            "type": "object",
            "properties": {
                "item_id": { "type": "string", "description": "The work item (id as work_queue_status lists it)." },
                "question": { "type": "string", "description": "What the operator is asked to decide." },
                "options": {
                    "type": "array",
                    "minItems": 1,
                    "description": "The answers the operator may choose from.",
                    "items": {
                        "type": "object",
                        "properties": {
                            "id": { "type": "string", "description": "A short id the answer is recorded by." },
                            "label": { "type": "string", "description": "What the operator reads on the option." },
                            "detail": { "type": "string", "description": "What choosing it means." },
                        },
                        "required": ["id", "label"],
                    },
                },
                "recommendation": { "type": "string", "description": "The id of the option you recommend." },
                "rationale": { "type": "string", "description": "Why you recommend it." },
                TARGET_DAEMON_INSTANCE_ID: {
                    "type": "string",
                    "description": "The host that holds the queue, as work_queue_list reports it; empty for this host."
                },
                "queue_id": {
                    "type": "string",
                    "description": "The work queue — the id of the session that owns it. The calling session's own queue when omitted."
                },
            },
            "required": ["item_id", "question", "options"],
        }),
    )
}

fn withdraw_question_tool_def() -> ToolDef {
    tool_def(
        WORK_ITEM_WITHDRAW_QUESTION,
        "Take back the open question on a work item without an answer (it no longer needs the operator). Refused when the item has no open question.",
        json!({
            "type": "object",
            "properties": {
                "item_id": { "type": "string", "description": "The work item (id as work_queue_status lists it)." },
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
