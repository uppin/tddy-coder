//! IPC for tddy-tools relay: Unix socket listener, request/response types.
//!
//! tddy-tools connects to the socket, sends JSON line requests, receives JSON line responses.
//! **`submit`** is acknowledged on the wire immediately after persisting the payload; the listener
//! then `try_send`s [`ToolCallRequest::SubmitActivity`] for the activity log only. **`ask`** and
//! **`approve`** block until the presenter responds via oneshot channels (requires
//! [`crate::presenter::Presenter::poll_tool_calls`]).

pub mod build;
mod client;
mod framing;
mod github_token_client;
mod listener;
mod log_file;
pub mod lsp;
pub mod restructure;
mod session_actions;
mod socket_client;
pub mod ssh_key;
pub mod transition;

pub use crate::api::client_wire::{
    AskQuestionItem, AskRequest, AskResponse, InvokeActionRelayRequest, InvokeActionRelayResponse,
    ListActionsRelayRequest, ListActionsRelayResponse, SubmitRequest, SubmitResponse,
    TransitionRequest,
};
pub use build::{
    build_executor, register_build_executor, BuildExecutor, BuildListQuery, BuildOptions,
};
pub use client::dispatch_toolcall;
pub use framing::{
    install_stdio_framing, stdio_framing, NoStdioFraming, StdioFramingAlreadyInstalled,
};
pub use github_token_client::{
    local_gh_source_value, parse_github_source, request_github_token, request_github_token_from,
    request_github_token_from_session, SessionTokenSource,
};
pub use listener::{
    start_toolcall_listener, start_toolcall_listener_with_conversation_handler,
    start_toolcall_listener_with_handlers, ListenerHandlers, ToolcallRpcService,
};
pub use log_file::set_toolcall_log_dir;
pub use lsp::{lsp_executor, register_lsp_executor, LspExecutor, LspQuery};
pub use restructure::{register_restructure_executor, restructure_executor, RestructureExecutor};
pub use session_actions::{register_session_action_engine, session_action_engine};
pub use socket_client::SocketToolcallClient;
pub use ssh_key::{request_ssh_key, SshKeyHandler, SshKeyRequest, SshKeyResponse};
pub use transition::{
    clear_transition_handler, register_transition_handler, transition_handler, TransitionHandler,
    TransitionRelayOutcome,
};

pub use crate::api::{
    store_submit_result, take_submit_result_for_goal, ConversationSpawnHandler,
    ConversationStartRequestWire, GithubCredentialHandler, RedactedToken,
    SpawnConversationRequestWire, StartConversationRequestWire, SubmitResultChannel,
    ToolCallRequest, ToolCallResponse, CONVERSATION_START_CANCEL_METHOD,
    CONVERSATION_START_STATUS_METHOD, GITHUB_TOKEN_METHOD, HOST_SESSION_SERVICE,
    SPAWN_CONVERSATION_METHOD, SSH_KEY_METHOD, START_CONVERSATION_METHOD,
};

use serde::Deserialize;
use tddy_workflow::ClarificationQuestion;

/// The line to write to the toolcall log: the wire line, except that a credential is withheld.
pub(crate) fn loggable_line(response: &ToolCallResponse) -> String {
    match response {
        ToolCallResponse::GithubTokenOk { .. } => {
            serde_json::json!({"status":"ok","token":"<withheld>"}).to_string()
        }
        other => other.to_json_line(),
    }
}

/// Wire format for submit request (from tddy-tools).
#[derive(Debug, Deserialize)]
pub struct SubmitRequestWire {
    pub r#type: String,
    pub goal: String,
    pub data: serde_json::Value,
}

/// Wire format for ask request (from tddy-tools).
#[derive(Debug, Deserialize)]
pub struct AskRequestWire {
    pub r#type: String,
    pub questions: Vec<ClarificationQuestion>,
}

/// Wire format for approve request (from MCP approval_prompt tool).
#[derive(Debug, Deserialize)]
pub struct ApproveRequestWire {
    pub r#type: String,
    pub tool_name: String,
    pub input: serde_json::Value,
}

/// Wire format for `transition` request (from tddy-tools, agent-driven orchestration).
#[derive(Debug, Deserialize)]
pub struct TransitionRequestWire {
    pub r#type: String,
    /// Target goal id to transition into.
    pub to: String,
    /// Explicit provisional marker. Subagents are instructed to pass `--provisional` (a Bash
    /// subprocess cannot see its own `parent_tool_use_id`), which sets this. A provisional
    /// transition is recorded but not committed until the orchestrator verifies and commits.
    #[serde(default)]
    pub provisional: bool,
    /// Set by Claude on subagent tool calls. Reserved for a future MCP-native transition path
    /// where the stream carries it automatically; a present value also forces provisional.
    #[serde(default)]
    pub parent_tool_use_id: Option<String>,
}

impl TransitionRequestWire {
    /// Whether this transition must be treated as provisional (subagent) — explicit flag or a
    /// present `parent_tool_use_id`.
    pub fn is_provisional(&self) -> bool {
        self.provisional || self.parent_tool_use_id.is_some()
    }
}

/// Wire format for `github-token` request (from tddy-tools). It names no session and no project:
/// the listener is bound per session, so which account answers is decided by who holds the socket.
#[derive(Debug, Deserialize)]
pub struct GithubTokenRequestWire {
    pub r#type: String,
}

/// Wire format for `list-actions` request (from tddy-tools).
#[derive(Debug, Deserialize)]
pub struct ListActionsRequestWire {
    pub r#type: String,
    /// Filter by relative-path prefix (e.g. `"packages/foo"`).
    #[serde(default)]
    pub path_prefix: Option<String>,
    /// Case-insensitive substring filter on id, summary, or path.
    #[serde(default)]
    pub query: Option<String>,
    /// Maximum actions to return (pagination).
    #[serde(default)]
    pub limit: Option<usize>,
    /// Zero-based offset into the sorted, filtered result.
    #[serde(default)]
    pub offset: Option<usize>,
}

/// Wire format for `invoke-action` request (from tddy-tools).
#[derive(Debug, Deserialize)]
pub struct InvokeActionRequestWire {
    pub r#type: String,
    /// Relative path identifier of the action (e.g. `packages/foo/build` or `run-tests`).
    pub action: String,
    /// JSON-encoded arguments object.
    pub data: String,
}

/// Wire format for `build-list` request (from tddy-tools).
#[derive(Debug, Deserialize)]
pub struct BuildListRequestWire {
    pub r#type: String,
    /// Repository root to discover `BUILD.yaml` manifests in.
    pub repo_dir: String,
    #[serde(default)]
    pub query: Option<String>,
    #[serde(default)]
    pub limit: Option<usize>,
    #[serde(default)]
    pub offset: Option<usize>,
}

/// Wire format for `build` request (from tddy-tools).
#[derive(Debug, Deserialize)]
pub struct BuildRequestWire {
    pub r#type: String,
    /// Repository root to discover `BUILD.yaml` manifests in.
    pub repo_dir: String,
    /// Target id to build.
    pub target: String,
    #[serde(default)]
    pub no_cache: bool,
    #[serde(default)]
    pub dry_run: bool,
}

#[cfg(test)]
mod build_wire_tests {
    use super::{build_executor, BuildListRequestWire, BuildRequestWire, ToolCallResponse};
    use serde_json::json;

    #[test]
    fn build_list_request_wire_parses_fully_populated_fields() {
        // Given — a fully populated request
        let full: BuildListRequestWire = serde_json::from_value(json!({
            "type": "build-list", "repo_dir": "/repo", "query": "q", "limit": 5, "offset": 2
        }))
        .unwrap();

        // Then — all fields are captured
        assert_eq!(full.repo_dir, "/repo");
        assert_eq!(full.query.as_deref(), Some("q"));
        assert_eq!(full.limit, Some(5));
        assert_eq!(full.offset, Some(2));
    }

    #[test]
    fn build_list_request_wire_parses_minimal_with_only_required_fields() {
        // Given — a minimal request (only required fields)
        let minimal: BuildListRequestWire =
            serde_json::from_value(json!({ "type": "build-list", "repo_dir": "/repo" })).unwrap();

        // Then — optional fields default to None
        assert_eq!(minimal.query, None);
        assert_eq!(minimal.limit, None);
        assert_eq!(minimal.offset, None);
    }

    #[test]
    fn build_request_wire_parses_flags_when_set_to_true() {
        // Given — explicit flags set to true
        let w: BuildRequestWire = serde_json::from_value(json!({
            "type": "build", "repo_dir": "/repo", "target": "pkg:bin", "no_cache": true, "dry_run": true
        }))
        .unwrap();

        // Then
        assert_eq!(w.target, "pkg:bin");
        assert!(w.no_cache, "expected no_cache to be true");
        assert!(w.dry_run, "expected dry_run to be true");
    }

    #[test]
    fn build_request_wire_flags_default_to_false_when_absent() {
        // Given — no flags supplied (defaults)
        let defaults: BuildRequestWire = serde_json::from_value(json!({
            "type": "build", "repo_dir": "/repo", "target": "pkg:bin"
        }))
        .unwrap();

        // Then — flags default to false
        assert!(
            !defaults.no_cache,
            "expected no_cache to be false by default"
        );
        assert!(!defaults.dry_run, "expected dry_run to be false by default");
    }

    #[test]
    fn build_json_response_ensures_status_ok() {
        // Given
        let response = ToolCallResponse::BuildJson {
            value: json!({ "targets": [], "total": 0 }),
        };

        // When
        let line = response.to_json_line();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();

        // Then
        assert_eq!(v["status"], "ok");
        assert_eq!(v["total"], 0);
    }

    #[test]
    fn build_json_response_preserves_existing_status() {
        // Given
        let response = ToolCallResponse::BuildJson {
            value: json!({ "status": "error", "message": "boom" }),
        };

        // When
        let line = response.to_json_line();
        let v: serde_json::Value = serde_json::from_str(&line).unwrap();

        // Then — pre-existing status field is not overwritten
        assert_eq!(v["status"], "error");
        assert_eq!(v["message"], "boom");
    }

    #[test]
    fn build_executor_unset_by_default_in_this_crate() {
        // tddy-core never registers an executor (that happens in tddy-coder), so the
        // relay handler reports "build support not enabled" here.

        // When
        let executor = build_executor();

        // Then
        assert!(
            executor.is_none(),
            "no executor should be registered in tddy-core"
        );
    }
}

#[cfg(test)]
mod spawn_conversation_wire_tests {
    use crate::api::SpawnConversationRequestWire;
    use serde_json::json;

    #[test]
    fn spawn_conversation_request_wire_parses_prompt_and_optional_branch() {
        // Given a fully populated spawn-conversation request
        let wire: SpawnConversationRequestWire = serde_json::from_value(json!({
            "type": "spawn-conversation",
            "prompt": "Implement the plan in plans/foo.md",
            "branch": "implement-foo",
            "base_ref": "feature/foo",
        }))
        .unwrap();

        // Then every field is captured
        assert_eq!(wire.prompt, "Implement the plan in plans/foo.md");
        assert_eq!(wire.branch.as_deref(), Some("implement-foo"));
        assert_eq!(wire.base_ref.as_deref(), Some("feature/foo"));
    }

    #[test]
    fn spawn_conversation_request_wire_defaults_branch_and_base_ref_to_none() {
        // Given a minimal request carrying only the required prompt
        let wire: SpawnConversationRequestWire = serde_json::from_value(json!({
            "type": "spawn-conversation",
            "prompt": "Start implementing",
        }))
        .unwrap();

        // Then the optional fields default to None
        assert_eq!(wire.branch, None);
        assert_eq!(wire.base_ref, None);
    }
}

#[cfg(test)]
mod client_wire_tests {
    use crate::api::client_wire::{
        AskQuestionItem, AskRequest, ListActionsRelayRequest, QuestionOption,
    };
    use serde_json::json;

    /// The client's ask request and the listener's `AskRequestWire` describe the same bytes: a
    /// question serialized here must deserialize there, options and `multiSelect` included. The
    /// two halves were in different crates until `#unbundle` node 5, with nothing checking that.
    #[test]
    fn an_ask_request_deserializes_as_the_listener_reads_it() {
        // Given
        let request = AskRequest {
            r#type: "ask".to_string(),
            questions: vec![AskQuestionItem {
                header: "Backend".to_string(),
                question: "Which coding backend?".to_string(),
                options: vec![QuestionOption {
                    label: "claude".to_string(),
                    description: "Claude Code".to_string(),
                }],
                multi_select: true,
            }],
        };

        // When
        let wire: super::AskRequestWire =
            serde_json::from_value(serde_json::to_value(&request).expect("serialize"))
                .expect("the listener must read what the client writes");

        // Then
        assert_eq!(wire.r#type, "ask");
        assert_eq!(wire.questions[0].header, "Backend");
        assert_eq!(wire.questions[0].options[0].label, "claude");
        assert!(wire.questions[0].multi_select);
    }

    /// An option sent without a `description` is a label-only option, not a parse failure —
    /// agents routinely omit it.
    #[test]
    fn an_option_without_a_description_reads_as_label_only() {
        // When
        let item: AskQuestionItem = serde_json::from_value(json!({
            "header": "Backend",
            "question": "Which coding backend?",
            "options": [{"label": "claude"}]
        }))
        .expect("a label-only option must parse");

        // Then
        assert_eq!(item.options[0].description, "");
        assert!(!item.multi_select);
    }

    /// `list-actions` omits every unset filter rather than sending nulls, so the listener's
    /// `Option` fields stay `None` instead of being handed an explicit null.
    #[test]
    fn a_list_actions_request_omits_the_filters_it_was_not_given() {
        // Given
        let request = ListActionsRelayRequest {
            r#type: "list-actions",
            path_prefix: None,
            query: Some("build".to_string()),
            limit: None,
            offset: None,
        };

        // When
        let sent = serde_json::to_value(&request).expect("serialize");

        // Then
        assert_eq!(sent, json!({"type": "list-actions", "query": "build"}));
    }
}
