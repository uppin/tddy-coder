//! The client half of the toolcall wire: what `tddy-tools`' CLI subcommands send over
//! `TDDY_SOCKET`, and what they parse back.
//!
//! Moved here from `tddy-tools`' `cli.rs` by `#unbundle` node 5. Every request shape below has a
//! server-side counterpart in the listener (`tddy_toolcall::toolcall`: `SubmitRequestWire`,
//! `AskRequestWire`, `TransitionRequestWire`, `ListActionsRequestWire`,
//! `InvokeActionRequestWire`) — which is the whole argument for the two halves living in
//! one crate: a field added to one and not the other is now a diff in one file tree, not a
//! cross-crate drift nothing checks.
//!
//! The response shapes have no server-side struct at all: `ToolCallResponse::to_json`
//! builds them as `serde_json::json!` literals, so these `Deserialize` structs are the only
//! written-down description of what a caller may rely on.

use serde::{Deserialize, Serialize};

pub use tddy_workflow::questions::QuestionOption;

/// Wire format for submit request (sent to socket).
#[derive(Debug, Serialize, Deserialize)]
pub struct SubmitRequest {
    pub r#type: String,
    pub goal: String,
    pub data: serde_json::Value,
}

/// Wire format for submit response (from socket).
#[derive(Debug, Serialize, Deserialize)]
pub struct SubmitResponse {
    pub status: String,
    pub goal: Option<String>,
    pub errors: Option<Vec<String>>,
    /// Transport / relay failures from tddy-coder (`ToolCallResponse::Error`).
    #[serde(default)]
    pub message: Option<String>,
}

/// Wire format for ask request (matches ClarificationQuestion).
#[derive(Debug, Serialize, Deserialize)]
pub struct AskRequest {
    pub r#type: String,
    pub questions: Vec<AskQuestionItem>,
}

/// One question in an [`AskRequest`].
///
/// Deliberately not [`tddy_workflow::ClarificationQuestion`](tddy_workflow::ClarificationQuestion), which the listener deserializes these into:
/// that type serializes `multi_select` under its own name and carries an `allow_other` field, so
/// substituting it would change the bytes on the wire. What the two *do* share is
/// [`QuestionOption`], re-exported above rather than declared a second time here.
#[derive(Debug, Clone, Deserialize, Serialize)]
pub struct AskQuestionItem {
    pub header: String,
    pub question: String,
    #[serde(default)]
    pub options: Vec<QuestionOption>,
    #[serde(default, rename = "multiSelect")]
    pub multi_select: bool,
}

/// Wire format for ask response.
#[derive(Debug, Serialize, Deserialize)]
pub struct AskResponse {
    pub status: String,
    pub answers: Option<String>,
    pub error: Option<String>,
}

/// Wire format for transition request (sent to socket).
#[derive(Debug, Serialize, Deserialize)]
pub struct TransitionRequest {
    pub r#type: String,
    pub to: String,
    pub provisional: bool,
}

/// Wire format for `list-actions` relay request (sent to TDDY_SOCKET).
#[derive(Debug, Serialize)]
pub struct ListActionsRelayRequest {
    pub r#type: &'static str,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub path_prefix: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub query: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub offset: Option<usize>,
}

/// Wire format for `list-actions` relay response.
#[derive(Debug, Deserialize)]
pub struct ListActionsRelayResponse {
    pub status: String,
    #[serde(default)]
    pub actions: Option<serde_json::Value>,
    #[serde(default)]
    pub total: Option<usize>,
    #[serde(default)]
    pub message: Option<String>,
}

/// Wire format for `invoke-action` relay request.
#[derive(Debug, Serialize)]
pub struct InvokeActionRelayRequest {
    pub r#type: &'static str,
    pub action: String,
    pub data: String,
}

/// Wire format for `invoke-action` relay response.
#[derive(Debug, Deserialize)]
pub struct InvokeActionRelayResponse {
    pub status: String,
    #[serde(default)]
    pub record: Option<serde_json::Value>,
    #[serde(default)]
    pub message: Option<String>,
    #[serde(default)]
    pub exit_code: Option<i32>,
}
