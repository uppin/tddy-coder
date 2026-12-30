//! The ACP frames a coding agent's streamed updates are recorded as.

use tddy_agent_backend_api::api::acp_update::{AcpToolStatus, AcpUpdate};
use tddy_service_acp::proto::{
    session_update, AcpAgentMessage, SessionUpdate, ToolCall, ToolCallId, ToolCallStatus,
    ToolCallUpdate, ToolCallUpdateFields, ToolKind,
};
use tddy_service_replay::acp_replay::{agent_text_frame, session_update_frame};

/// The ACP frame one streamed update is replayed as. Reasoning and plans are not recorded: a transcript holds
/// what a turn said and did, as a turn recorded whole does.
pub(crate) fn update_frame(update: AcpUpdate, at: i64) -> Option<AcpAgentMessage> {
    let update = match update {
        AcpUpdate::Text(text) => return Some(agent_text_frame(&text, at)),
        AcpUpdate::ToolCall {
            id,
            title,
            kind,
            raw_input,
        } => session_update::Update::ToolCall(ToolCall {
            tool_call_id: Some(ToolCallId { value: id }),
            title,
            kind: tool_kind_of(&kind) as i32,
            status: ToolCallStatus::InProgress as i32,
            raw_input: raw_input.map(|input| input.to_string()),
            ..Default::default()
        }),
        AcpUpdate::ToolCallUpdate {
            id,
            title,
            status,
            raw_output,
        } => session_update::Update::ToolCallUpdate(ToolCallUpdate {
            tool_call_id: Some(ToolCallId { value: id }),
            fields: Some(ToolCallUpdateFields {
                title,
                status: status.map(|status| tool_status_of(status) as i32),
                raw_output: raw_output.map(|output| output.to_string()),
                ..Default::default()
            }),
        }),
        // A whole record is a `tool_call` again: the web keeps the latest `tool_call` of an id and ignores
        // `tool_call_update`, so the record it supersedes must be replaced by a `tool_call`, not an update.
        AcpUpdate::ToolCallRecord {
            id,
            title,
            kind,
            status,
            raw_input,
            raw_output,
        } => session_update::Update::ToolCall(ToolCall {
            tool_call_id: Some(ToolCallId { value: id }),
            title,
            kind: tool_kind_of(&kind) as i32,
            status: tool_status_of(status) as i32,
            raw_input: raw_input.map(|input| input.to_string()),
            raw_output: raw_output.map(|output| output.to_string()),
            ..Default::default()
        }),
        AcpUpdate::Thought(_) | AcpUpdate::Plan(_) => return None,
    };
    Some(session_update_frame(
        SessionUpdate {
            update: Some(update),
        },
        at,
    ))
}

/// The ACP tool kind a driver's wire spelling names. A kind this crate does not know reads as `other`, as the
/// protocol reads an unknown kind.
fn tool_kind_of(kind: &str) -> ToolKind {
    match kind {
        "read" => ToolKind::Read,
        "edit" => ToolKind::Edit,
        "delete" => ToolKind::Delete,
        "move" => ToolKind::Move,
        "search" => ToolKind::Search,
        "execute" => ToolKind::Execute,
        "think" => ToolKind::Think,
        "fetch" => ToolKind::Fetch,
        _ => ToolKind::Other,
    }
}

fn tool_status_of(status: AcpToolStatus) -> ToolCallStatus {
    match status {
        AcpToolStatus::Pending => ToolCallStatus::Pending,
        AcpToolStatus::InProgress => ToolCallStatus::InProgress,
        AcpToolStatus::Completed => ToolCallStatus::Completed,
        AcpToolStatus::Failed => ToolCallStatus::Failed,
    }
}
