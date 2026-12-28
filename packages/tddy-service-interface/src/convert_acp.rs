//! The pure builders of the ACP protobuf mirror, extracted with the protocol.
//!
//! The conversions that reach `tddy-core` types (`PresenterEvent`, `ClarificationQuestion`,
//! `UserIntent`) stayed in `tddy-service`, which owns them: this module carries only the builders
//! written purely on the generated `proto::acp` types, so a crate that needs nothing but the
//! protocol can build frames without linking the implementation.

use crate::proto::acp::{
    acp_agent_message, content_block, session_update, AcpAgentMessage, ContentBlock, ContentChunk,
    Plan, PlanEntry, PlanEntryStatus, PromptResponse, SessionId, SessionNotification,
    SessionUpdate, StopReason, TextContent, ToolCall, ToolCallId, ToolCallStatus, ToolCallUpdate,
    ToolCallUpdateFields,
};

/// Build a text [`ContentBlock`].
fn text_block(text: String) -> ContentBlock {
    ContentBlock {
        block: Some(content_block::Block::Text(TextContent { text })),
    }
}

/// A text `agent_message_chunk` session update.
pub fn agent_message_chunk(text: String) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::AgentMessageChunk(ContentChunk {
            content: Some(text_block(text)),
        })),
    }
}

/// A text `user_message_chunk` session update (the echoed operator prompt).
pub fn user_message_chunk(text: String) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::UserMessageChunk(ContentChunk {
            content: Some(text_block(text)),
        })),
    }
}

/// A text `agent_thought_chunk` session update. **tddy convention:** this channel (which has no
/// other producer — model "thinking" is discarded upstream) carries the workflow **goal/section
/// header** so the web can render it as a distinct "goal" bubble. External ACP clients render it as
/// agent thinking, which is acceptable.
pub fn agent_thought_chunk(text: String) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::AgentThoughtChunk(ContentChunk {
            content: Some(text_block(text)),
        })),
    }
}

/// A one-shot `tool_call` (status `Completed`, fixed id) used to carry a non-tool **activity/system
/// log line** as a distinct "activity" bubble on the web (ACP has no system-message concept).
pub fn activity_tool_call(text: String) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::ToolCall(ToolCall {
            tool_call_id: Some(ToolCallId {
                value: "activity".to_string(),
            }),
            title: text,
            status: ToolCallStatus::Completed as i32,
            ..Default::default()
        })),
    }
}

/// Stable tool-call id string for a numeric handle.
fn tool_call_id(id: u64) -> Option<ToolCallId> {
    Some(ToolCallId {
        value: format!("tool-{id}"),
    })
}

/// A `tool_call` opening in the `InProgress` state (stable id + title).
pub fn tool_call_started(id: u64, title: &str) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::ToolCall(ToolCall {
            tool_call_id: tool_call_id(id),
            title: title.to_string(),
            status: ToolCallStatus::InProgress as i32,
            ..Default::default()
        })),
    }
}

/// A `tool_call_update` marking a tool call `Completed`.
pub fn tool_call_completed(id: u64) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::ToolCallUpdate(ToolCallUpdate {
            tool_call_id: tool_call_id(id),
            fields: Some(ToolCallUpdateFields {
                status: Some(ToolCallStatus::Completed as i32),
                ..Default::default()
            }),
        })),
    }
}

/// A `tool_call_update` keeping a tool call `InProgress` (a progress ping).
pub fn tool_call_progress(id: u64) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::ToolCallUpdate(ToolCallUpdate {
            tool_call_id: tool_call_id(id),
            fields: Some(ToolCallUpdateFields {
                status: Some(ToolCallStatus::InProgress as i32),
                ..Default::default()
            }),
        })),
    }
}

/// A `plan` entry with the given content and status.
pub fn plan_entry(content: String, status: PlanEntryStatus) -> PlanEntry {
    PlanEntry {
        content,
        priority: 0, // PLAN_ENTRY_PRIORITY_UNSPECIFIED
        status: status as i32,
    }
}

/// A `plan` session update carrying the current entry list.
pub fn plan_update(entries: &[PlanEntry]) -> SessionUpdate {
    SessionUpdate {
        update: Some(session_update::Update::Plan(Plan {
            entries: entries.to_vec(),
        })),
    }
}

/// Outbound: wrap a `SessionUpdate` as an `AcpAgentMessage` notification (unsolicited: no `id`).
pub fn session_update_message(session_id: &str, update: SessionUpdate) -> AcpAgentMessage {
    AcpAgentMessage {
        id: 0,
        msg: Some(acp_agent_message::Msg::SessionUpdate(SessionNotification {
            session_id: Some(SessionId {
                value: session_id.to_string(),
            }),
            update: Some(update),
            // Live stream leaves this unset; the persisted replay stamps the real event time.
            timestamp_unix_ms: 0,
        })),
    }
}

/// Outbound: a terminal prompt response carrying a stop reason.
pub fn prompt_response(id: u64, stop_reason: StopReason) -> AcpAgentMessage {
    AcpAgentMessage {
        id,
        msg: Some(acp_agent_message::Msg::Prompt(PromptResponse {
            stop_reason: stop_reason as i32,
        })),
    }
}

/// Inbound: the text of a prompt's content blocks joined into one string (mirrors
/// `acp_agent::prompt_text`, only `Text` blocks contribute).
pub fn prompt_text(blocks: &[ContentBlock]) -> String {
    let mut out = String::new();
    for block in blocks {
        if let Some(content_block::Block::Text(t)) = &block.block {
            if !out.is_empty() {
                out.push('\n');
            }
            out.push_str(&t.text);
        }
    }
    out
}
