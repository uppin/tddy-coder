//! The relay's request and response values, and the response's wire line.

use tddy_workflow::ClarificationQuestion;
use tokio::sync::oneshot;

/// Request from tddy-tools (internal, with response channel).
#[derive(Debug)]
pub enum ToolCallRequest {
    /// Presenter should log activity for a submit that was already acknowledged on the wire.
    /// The relay stores results and sends `SubmitOk` to `tddy-tools` immediately so the client
    /// never depends on the presenter loop being scheduled (avoids timeouts when `poll_workflow`
    /// holds the presenter lock for a long time).
    SubmitActivity {
        goal: String,
        data: serde_json::Value,
    },
    Ask {
        questions: Vec<ClarificationQuestion>,
        response_tx: oneshot::Sender<ToolCallResponse>,
    },
    Approve {
        tool_name: String,
        input: serde_json::Value,
        response_tx: oneshot::Sender<ToolCallResponse>,
    },
}

/// Response to tddy-tools (internal enum; serialized to wire format).
#[derive(Debug, Clone)]
pub enum ToolCallResponse {
    SubmitOk {
        goal: String,
    },
    SubmitError {
        errors: Vec<String>,
    },
    AskAnswer {
        answers: String,
    },
    ApproveResult {
        allow: bool,
    },
    Error {
        message: String,
    },
    /// Successful `list-actions` relay response.
    ActionsList {
        actions: serde_json::Value,
        total: usize,
    },
    /// Successful `invoke-action` relay response.
    ActionInvokeOk {
        record: serde_json::Value,
    },
    /// Failed `invoke-action` relay response (carries exit_code for the client).
    ActionInvokeError {
        message: String,
        exit_code: i32,
    },
    /// Successful `build` / `build-list` relay response (carries the full JSON
    /// object produced by the build executor; `status:"ok"` is ensured here).
    BuildJson {
        value: serde_json::Value,
    },
    /// Authoritative `transition` committed; carries the next goal's instructions for the agent.
    TransitionOk {
        instructions: String,
    },
    /// Provisional (subagent) `transition` recorded; the orchestrator must verify and commit.
    TransitionProvisional {
        to: String,
    },
    /// `transition` refused (illegal edge, no-op, or persistence failure).
    TransitionRejected {
        reason: String,
    },
    /// A `spawn-conversation` relay succeeded; carries the new child session id.
    SpawnConversationOk {
        session_id: String,
    },
    /// A `start-conversation`, `conversation-start-status` or `conversation-start-cancel` relay
    /// succeeded; carries the start's handle, its ledger record, or the cancel's acknowledgement.
    ConversationStartJson {
        value: serde_json::Value,
    },
    /// A `github-token` relay succeeded; carries the token the session's project account resolved
    /// to. A refusal travels as [`ToolCallResponse::Error`] with the resolver's own message.
    GithubTokenOk {
        token: RedactedToken,
    },
    /// An `ssh-key` relay succeeded: the session's host answered the agent's ask. The answer
    /// carries no secret by construction (`SshKeyResponse` has no secret field), so the wire body
    /// is exactly its JSON.
    SshKeyOk {
        answer: crate::api::ssh_key::SshKeyResponse,
    },
}

/// A credential that cannot be printed by accident: its `Debug` is fixed text, so a response
/// holding one can be logged or `{:?}`-formatted without disclosing it.
#[derive(Clone, PartialEq, Eq)]
pub struct RedactedToken(String);

impl RedactedToken {
    /// The token itself — for the one place that puts it on the wire.
    fn expose(&self) -> &str {
        &self.0
    }
}

impl From<String> for RedactedToken {
    fn from(token: String) -> Self {
        Self(token)
    }
}

impl From<&str> for RedactedToken {
    fn from(token: &str) -> Self {
        Self(token.to_string())
    }
}

impl std::fmt::Debug for RedactedToken {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("RedactedToken(<redacted>)")
    }
}

impl ToolCallResponse {
    pub fn to_json_line(&self) -> String {
        let wire = match self {
            ToolCallResponse::SubmitOk { goal } => {
                serde_json::json!({"status":"ok","goal":goal})
            }
            ToolCallResponse::SubmitError { errors } => {
                serde_json::json!({"status":"error","errors":errors})
            }
            ToolCallResponse::AskAnswer { answers } => {
                serde_json::json!({"status":"ok","answers":answers})
            }
            ToolCallResponse::ApproveResult { allow } => {
                serde_json::json!({"status":"ok","decision":if *allow { "allow" } else { "deny" }})
            }
            ToolCallResponse::Error { message } => {
                serde_json::json!({"status":"error","message":message})
            }
            ToolCallResponse::ActionsList { actions, total } => {
                serde_json::json!({"status":"ok","actions":actions,"total":total})
            }
            ToolCallResponse::ActionInvokeOk { record } => {
                serde_json::json!({"status":"ok","record":record})
            }
            ToolCallResponse::ActionInvokeError { message, exit_code } => {
                serde_json::json!({"status":"error","message":message,"exit_code":exit_code})
            }
            ToolCallResponse::BuildJson { value } => {
                let mut value = value.clone();
                if let serde_json::Value::Object(map) = &mut value {
                    map.entry("status".to_string())
                        .or_insert_with(|| serde_json::Value::String("ok".to_string()));
                }
                value
            }
            ToolCallResponse::TransitionOk { instructions } => {
                serde_json::json!({"status":"ok","instructions":instructions})
            }
            ToolCallResponse::TransitionProvisional { to } => {
                serde_json::json!({
                    "status":"ok",
                    "provisional":true,
                    "to":to,
                    "message":"Provisional transition recorded. The orchestrator must verify your work and commit the transition.",
                })
            }
            ToolCallResponse::TransitionRejected { reason } => {
                serde_json::json!({"status":"rejected","reason":reason})
            }
            ToolCallResponse::SpawnConversationOk { session_id } => {
                serde_json::json!({"status":"ok","session_id":session_id})
            }
            ToolCallResponse::ConversationStartJson { value } => {
                let mut value = value.clone();
                if let serde_json::Value::Object(map) = &mut value {
                    map.entry("status".to_string())
                        .or_insert_with(|| serde_json::Value::String("ok".to_string()));
                }
                value
            }
            ToolCallResponse::GithubTokenOk { token } => {
                serde_json::json!({"status":"ok","token":token.expose()})
            }
            ToolCallResponse::SshKeyOk { answer } => {
                serde_json::to_value(answer).unwrap_or(serde_json::Value::Null)
            }
        };
        wire.to_string()
    }
}
