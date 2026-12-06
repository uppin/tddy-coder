//! `AppDebug*` — session tools that reach the operator's running dashboard window, a browser tab or
//! the Tddy Desktop webview (`#app-debug`). Node n1 (`windows`) owns this module and its first tool,
//! `AppDebugListWindows`; later nodes add their tools here.
//!
//! The engine owns the names and schemas only. Whether a session is offered the tools, and whether a
//! call is served, is the daemon's gate (`tddy-app-debug`), reached through [`AppDebugPort`].
//! Feature doc: docs/ft/coder/1-WIP/PRD-2026-12-06-app-debug-tools.md.

use async_trait::async_trait;

use crate::catalog::ToolDef;
use crate::ToolOutcome;

pub const APP_DEBUG_LIST_WINDOWS: &str = "AppDebugListWindows";

/// Whether `name` is one of the app debug tools.
pub fn is_app_debug_tool(name: &str) -> bool {
    matches!(name, APP_DEBUG_LIST_WINDOWS)
}

/// The app debug tools' definitions.
pub fn app_debug_tool_defs() -> Vec<ToolDef> {
    vec![ToolDef {
        name: APP_DEBUG_LIST_WINDOWS.to_string(),
        description:
            "List the operator's dashboard windows attached to this daemon — browser tabs \
                      and the Tddy Desktop window — with each window's id, target, transport, user \
                      agent, page path, when it attached and what it supports. Only the operator's \
                      own windows are listed."
                .to_string(),
        input_schema_json: serde_json::json!({ "type": "object", "properties": {} }).to_string(),
    }]
}

/// One app debug tool call as the daemon receives it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AppDebugCall {
    pub session_token: String,
    pub session_id: String,
    pub tool_name: String,
    pub args_json: String,
    pub daemon_instance_id: String,
}

/// What the tools need from the daemon: its gate, and what an admitted call reads.
#[async_trait]
pub trait AppDebugPort: Send + Sync {
    /// Whether `session_id` is offered the tools for the holder of `session_token`.
    async fn offers(&self, session_token: &str, session_id: &str) -> bool;

    /// Run `call` past the gate and answer it: the answer as JSON, or the refusal's reason.
    async fn call(&self, call: &AppDebugCall) -> Result<String, String>;
}

/// Run an app debug tool through `port`: the port's answer is the tool's result, and its refusal
/// reason is the tool's error message. Whether the call is served at all is the port's gate; the
/// engine adds nothing to either.
pub async fn execute_app_debug_tool(port: &dyn AppDebugPort, call: &AppDebugCall) -> ToolOutcome {
    match port.call(call).await {
        Ok(result_json) => ToolOutcome::ok(result_json),
        Err(reason) => ToolOutcome::err(reason),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// A port that refuses every call with one reason, or answers every call with one result.
    struct APort(Result<String, String>);

    #[async_trait]
    impl AppDebugPort for APort {
        async fn offers(&self, _session_token: &str, _session_id: &str) -> bool {
            true
        }

        async fn call(&self, _call: &AppDebugCall) -> Result<String, String> {
            self.0.clone()
        }
    }

    fn a_list_windows_call() -> AppDebugCall {
        AppDebugCall {
            session_token: "agent-token".to_string(),
            session_id: "session".to_string(),
            tool_name: APP_DEBUG_LIST_WINDOWS.to_string(),
            args_json: "{}".to_string(),
            daemon_instance_id: String::new(),
        }
    }

    #[tokio::test]
    async fn an_answer_from_the_port_is_the_tools_result() {
        // Given a port that answers
        let port = APort(Ok(r#"{"windows":[]}"#.to_string()));

        // When the tool runs through it
        let outcome = execute_app_debug_tool(&port, &a_list_windows_call()).await;

        // Then the answer is the result, and it is not an error
        assert_eq!(
            (outcome.is_error, outcome.result_json.as_str()),
            (false, r#"{"windows":[]}"#)
        );
    }

    #[tokio::test]
    async fn a_refusal_from_the_port_is_an_error_naming_its_reason() {
        // Given a port whose gate refuses
        let port = APort(Err(
            "the operator has not switched this session on".to_string()
        ));

        // When the tool runs through it
        let outcome = execute_app_debug_tool(&port, &a_list_windows_call()).await;

        // Then the outcome is an error carrying the refusal's reason
        assert_eq!(
            (outcome.is_error, outcome.error_message.as_str()),
            (true, "the operator has not switched this session on")
        );
    }
}
