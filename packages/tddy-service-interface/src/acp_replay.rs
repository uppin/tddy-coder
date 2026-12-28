//! The pure ACP frame builders of the transcript replay, extracted with the protocol.
//!
//! The session's replayable transcript itself (`acp-transcript.jsonl`, its file I/O, and the
//! mappings that reach `tddy-core`) stayed in `tddy-service`, which owns the replay: this module
//! carries only the frame functions built purely on the generated `proto::acp` types, so a crate
//! that needs nothing but the protocol can stamp and wrap frames without linking the
//! implementation.

use crate::convert_acp::agent_message_chunk;
use crate::proto::acp::{acp_agent_message, AcpAgentMessage, SessionNotification, SessionUpdate};

/// Wrap a `SessionUpdate` in a `SessionNotification` frame stamped at `at_unix_ms`.
pub fn session_update_frame(update: SessionUpdate, at_unix_ms: i64) -> AcpAgentMessage {
    AcpAgentMessage {
        id: 0,
        msg: Some(acp_agent_message::Msg::SessionUpdate(SessionNotification {
            session_id: None,
            update: Some(update),
            timestamp_unix_ms: at_unix_ms,
        })),
    }
}

/// Build an agent-text transcript frame (an `agent_message_chunk`) stamped at `at_unix_ms`.
pub fn agent_text_frame(text: &str, at_unix_ms: i64) -> AcpAgentMessage {
    session_update_frame(agent_message_chunk(text.to_string()), at_unix_ms)
}
