//! `AppDebug*` — session tools that reach the operator's running dashboard window, a browser tab or
//! the Tddy Desktop webview (`#app-debug`). Node n1 (`windows`) owns this module and its first tool,
//! `AppDebugListWindows`; later nodes add their tools here.
//!
//! The engine owns the names and schemas only. Whether a session is offered the tools, and whether a
//! call is served, is the daemon's gate (`tddy-app-debug`), reached through [`AppDebugPort`].
//! Feature doc: docs/ft/coder/app-debug-tools.md.

use async_trait::async_trait;

use tddy_tool_engine_contract::{ToolDef, ToolOutcome};

pub const APP_DEBUG_LIST_WINDOWS: &str = "AppDebugListWindows";
/// `#app-debug` n2.
pub const APP_DEBUG_READ_LOGS: &str = "AppDebugReadLogs";
/// `#app-debug` n2.
pub const APP_DEBUG_GET_LOG_LEVEL: &str = "AppDebugGetLogLevel";
/// `#app-debug` n2.
pub const APP_DEBUG_SET_LOG_LEVEL: &str = "AppDebugSetLogLevel";
/// `#app-debug` n3.
pub const APP_DEBUG_EVAL: &str = "AppDebugEval";
/// `#app-debug` n4.
pub const APP_DEBUG_READ_STATE: &str = "AppDebugReadState";
/// `#app-debug` n4.
pub const APP_DEBUG_QUERY_DOM: &str = "AppDebugQueryDom";

/// Whether `name` is one of the app debug tools.
pub fn is_app_debug_tool(name: &str) -> bool {
    matches!(
        name,
        APP_DEBUG_LIST_WINDOWS
            | APP_DEBUG_READ_LOGS
            | APP_DEBUG_GET_LOG_LEVEL
            | APP_DEBUG_SET_LOG_LEVEL
            | APP_DEBUG_EVAL
            | APP_DEBUG_READ_STATE
            | APP_DEBUG_QUERY_DOM
    )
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
    .into_iter()
    .chain(log_tool_defs())
    .chain(eval_tool_defs())
    .chain(inspect_tool_defs())
    .collect()
}

/// `#app-debug` n2: the window's captured DEBUG logs and its `debug` mask.
fn log_tool_defs() -> Vec<ToolDef> {
    let window_id = serde_json::json!({
        "type": "string",
        "description": "The window to ask, from AppDebugListWindows."
    });
    vec![
        ToolDef {
            name: APP_DEBUG_READ_LOGS.to_string(),
            description: "Tail a dashboard window's captured log lines (its `debug` namespaces and \
                          console calls) from a cursor. Secrets are redacted by the page. Pass the \
                          returned next_cursor to read on."
                .to_string(),
            input_schema_json: serde_json::json!({
                "type": "object",
                "properties": {
                    "window_id": window_id,
                    "cursor": { "type": "integer", "minimum": 0, "description": "0 reads from the oldest line still held." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 2000 }
                },
                "required": ["window_id"]
            })
            .to_string(),
        },
        ToolDef {
            name: APP_DEBUG_GET_LOG_LEVEL.to_string(),
            description: "A dashboard window's current `debug` mask and every namespace it has \
                          seen since it loaded."
                .to_string(),
            input_schema_json: serde_json::json!({
                "type": "object",
                "properties": { "window_id": window_id },
                "required": ["window_id"]
            })
            .to_string(),
        },
        ToolDef {
            name: APP_DEBUG_SET_LOG_LEVEL.to_string(),
            description: "Set a dashboard window's `debug` mask (`tddy:*` namespaces only), or \
                          reset it to the configured one. The change lasts until the page reloads."
                .to_string(),
            input_schema_json: serde_json::json!({
                "type": "object",
                "properties": {
                    "window_id": window_id,
                    "mask": { "type": "string", "description": "Comma-separated `tddy:*` namespaces, e.g. tddy:rpc:*,tddy:term:*" },
                    "reset": { "type": "boolean" }
                },
                "required": ["window_id"]
            })
            .to_string(),
        },
    ]
}

/// `#app-debug` n3: evaluate a script in a dashboard window after the operator approves it there.
fn eval_tool_defs() -> Vec<ToolDef> {
    vec![ToolDef {
        name: APP_DEBUG_EVAL.to_string(),
        description: "Evaluate a script in a dashboard window. The operator sees the full script \
                      in that window and must click Run within 60 s; Deny or no answer refuses it. \
                      The script is an async function body, so it may await; return a \
                      JSON-serialisable value. The script runs with the operator's sign-in."
            .to_string(),
        input_schema_json: serde_json::json!({
            "type": "object",
            "properties": {
                "window_id": { "type": "string", "description": "The window, from AppDebugListWindows." },
                "script": { "type": "string", "maxLength": 16384 }
            },
            "required": ["window_id", "script"]
        })
        .to_string(),
    }]
}

/// `#app-debug` n4: registered app state and read-only CSS/DOM queries.
fn inspect_tool_defs() -> Vec<ToolDef> {
    let window_id = serde_json::json!({
        "type": "string",
        "description": "The window to ask, from AppDebugListWindows."
    });
    vec![
        ToolDef {
            name: APP_DEBUG_READ_STATE.to_string(),
            description: "Read app state a dashboard window explicitly exposes. Without a name, \
                          lists the registered readers; with one, returns its JSON (size-capped). \
                          Token, vault and credential stores are never readable."
                .to_string(),
            input_schema_json: serde_json::json!({
                "type": "object",
                "properties": {
                    "window_id": window_id,
                    "name": { "type": "string" }
                },
                "required": ["window_id"]
            })
            .to_string(),
        },
        ToolDef {
            name: APP_DEBUG_QUERY_DOM.to_string(),
            description: "Run a read-only CSS selector query in a dashboard window: the match \
                          count, and per element (up to the limit) its tag, id, classes, \
                          attributes, a text excerpt, its box, whether it is visible, and the \
                          computed-style properties you name. Nothing in the page changes."
                .to_string(),
            input_schema_json: serde_json::json!({
                "type": "object",
                "properties": {
                    "window_id": window_id,
                    "selector": { "type": "string" },
                    "root": { "type": "string", "description": "Query inside the first match of this selector." },
                    "limit": { "type": "integer", "minimum": 1, "maximum": 50 },
                    "styles": { "type": "array", "items": { "type": "string" }, "maxItems": 20 }
                },
                "required": ["window_id", "selector"]
            })
            .to_string(),
        },
    ]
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
