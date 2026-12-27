//! The pure wire-message constructors of the `TddyRemote` protocol.
//!
//! The conversions that reach `tddy-core` types stayed in `tddy-service`, which owns them: this
//! module carries only the constructor written purely on the generated `gen` types, so a crate
//! that needs nothing but the protocol can build the same message without linking the
//! implementation.

use crate::gen::{
    app_mode_proto, server_message, AppModeDocumentReview, AppModeProto, ModeChanged, ServerMessage,
};

/// Build ServerMessage for session-document approval elicitation (ModeChanged with DocumentReview).
pub fn session_document_approval_to_server_message(content: String) -> ServerMessage {
    use server_message::Event;
    ServerMessage {
        event: Some(Event::ModeChanged(ModeChanged {
            mode: Some(AppModeProto {
                variant: Some(app_mode_proto::Variant::DocumentReview(
                    AppModeDocumentReview { content },
                )),
            }),
        })),
    }
}
