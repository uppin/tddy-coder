//! The payload-to-request mapping of an agent's lifecycle hook: what a hook's stdin JSON
//! becomes as the two hook reports (`ReportSessionStatus`, `ReportAgentActivity`) the daemon's
//! activity handling serves.
//!
//! It lives in the interface, so every hook path maps a payload the same way: the local
//! `tddy-tools session-hook` (which reports over HTTP or the agent-tool socket) and a
//! target session's hook-log follower in `tddy-agent-launch` (which delivers in-process). There
//! is one mapping, not a copy per path.

use serde::Deserialize;
use tddy_service_interface::proto::activity::{
    ReportAgentActivityRequest, ReportSessionStatusRequest,
};
use tddy_session_activity_rules::hook_status::{
    activity_status_from_hook_with_tool, hook_event_asks_a_question, hook_event_fields,
    parse_hook_event, SessionActivityStatus, ASK_USER_QUESTION_TOOL, REQUEST_USER_INPUT_TOOL,
};
use tddy_session_activity_rules::usage_limit::{
    classify_failure, StopFailureKind, STOP_FAILURE_EVENT,
};

/// The `NOT_FOUND` message a hook report carries when its session's `.session.yaml` is not on
/// disk yet: the start writes it after the launch, and the session's followers start inside the
/// launch (n1). A follower holding a refused line retries on exactly this, so a refused line is
/// never treated as consumed.
pub const SESSION_NOT_REGISTERED_YET: &str = "session not found";

/// The `ReportSessionStatus` request the hook event in `stdin_json` becomes, or `None` for an
/// event that maps to no status. `event` is the hook command's own event name, used when the
/// payload names none (Claude Code hooks bake it in; Cursor's rely on the payload alone). A
/// `WaitingForInput` report carries the event's own `message` — the question the agent is
/// waiting on — which the daemon records as the session's pending question.
pub fn session_status_request(
    session_id: &str,
    hook_token: &str,
    os_user: &str,
    event: &str,
    stdin_json: &str,
) -> Option<ReportSessionStatusRequest> {
    let parsed = parse_hook_event(stdin_json).ok();
    let notification_type = parsed.as_ref().and_then(|ev| ev.notification_type.clone());
    let tool_name = parsed.as_ref().and_then(|ev| ev.tool_name.clone());
    let hook_event_name = parsed
        .as_ref()
        .map(|ev| ev.hook_event_name.as_str())
        .filter(|s| !s.is_empty())
        .unwrap_or(event);
    let hook_fields = hook_event_fields(stdin_json);
    // A `StopFailure` is a status only when its error is a usage limit (`#queue-truth` 8/12): any
    // other API error reports nothing, as every hook event with no status does. The daemon reads the
    // reset time off the `hook_fields` this report carries.
    let status = if hook_event_name == STOP_FAILURE_EVENT {
        match classify_failure(hook_event_name, &hook_fields)? {
            StopFailureKind::UsageLimited { .. } => SessionActivityStatus::UsageLimited,
            StopFailureKind::Other { .. } => return None,
        }
    } else {
        activity_status_from_hook_with_tool(
            hook_event_name,
            notification_type.as_deref(),
            tool_name.as_deref(),
        )?
    };

    // Which conversation reports, and every top-level string field of the event: the daemon matches
    // the session's agent spec's `conversation.rotation` against them.
    let agent_conversation_id = parsed
        .as_ref()
        .and_then(|ev| ev.session_id.clone())
        .unwrap_or_default();

    // A permission or a question carries what is asked — the event, the tool and that tool's input —
    // and none of the agent's own words: the `Notification` hook that follows the same prompt says
    // those.
    if hook_event_asks_a_question(hook_event_name, tool_name.as_deref()) {
        let tool_input_json = parsed
            .as_ref()
            .and_then(|ev| ev.tool_input.as_ref())
            .map(serde_json::Value::to_string)
            .unwrap_or_default();
        return Some(ReportSessionStatusRequest {
            session_id: session_id.to_string(),
            hook_token: hook_token.to_string(),
            os_user: os_user.to_string(),
            status: status.as_wire().to_string(),
            message: String::new(),
            hook_event_name: hook_event_name.to_string(),
            tool_name: tool_name.unwrap_or_default(),
            tool_input_json,
            agent_conversation_id,
            hook_fields,
        });
    }

    let message = match status {
        SessionActivityStatus::WaitingForInput => parsed.as_ref().and_then(|ev| ev.message.clone()),
        _ => None,
    }
    .unwrap_or_default();
    Some(ReportSessionStatusRequest {
        session_id: session_id.to_string(),
        hook_token: hook_token.to_string(),
        os_user: os_user.to_string(),
        status: status.as_wire().to_string(),
        message,
        hook_event_name: hook_event_name.to_string(),
        tool_name: String::new(),
        tool_input_json: String::new(),
        agent_conversation_id,
        hook_fields,
    })
}

/// For a `UsageLimited` report, the reset time its `StopFailure` event gave (`Some(None)` when it
/// gave none); `None` for every other report (`#queue-truth` 8/12). The hook reports the status and
/// carries the event's fields; the daemon reads the time off them, as it reads a rotation's.
pub fn usage_limit_reset(req: &ReportSessionStatusRequest) -> Option<Option<String>> {
    if req.status != SessionActivityStatus::UsageLimited.as_wire() {
        return None;
    }
    match classify_failure(&req.hook_event_name, &req.hook_fields) {
        Some(StopFailureKind::UsageLimited { resets_at }) => Some(resets_at),
        _ => Some(None),
    }
}

/// The text of a `UsageLimited` status notification that names the reset time: the operator's line,
/// ending *— resets HH:MM*, which the work queue reads back with
/// [`resets_at_in`](tddy_session_activity_rules::usage_limit::resets_at_in) (`#queue-truth` 8/12).
pub fn usage_limit_notification_text(label: &str, product: &str, resets_at: &str) -> String {
    format!("⛔ Session {label}: {product} stopped by a usage limit — resets {resets_at}")
}

/// Antigravity's nested tool call object (`toolCall: { id, name, args }`).
#[derive(Debug, Default, Deserialize)]
struct AntigravityToolCall {
    #[serde(default)]
    id: Option<String>,
    #[serde(default)]
    name: Option<String>,
    #[serde(default)]
    args: Option<serde_json::Value>,
}

/// Tool-payload subset of a hook's stdin JSON.
///
/// Parsed separately from the rules'
/// [`HookEvent`](tddy_session_activity_rules::hook_status::HookEvent) on purpose: `HookEvent`
/// derives `Eq`, which
/// `serde_json::Value` does not implement, so these dynamic fields cannot live there. Every field
/// is optional — the event type determines which are present (`tool_response` only on
/// `PostToolUse`, Cursor's `tool_output` string and `tool_use_id` only on its tool hooks,
/// Antigravity's `toolCall`, `result`, and `error`).
#[derive(Debug, Default, Deserialize)]
struct HookToolPayload {
    #[serde(default)]
    tool_name: Option<String>,
    #[serde(default)]
    tool_input: Option<serde_json::Value>,
    #[serde(default)]
    tool_response: Option<serde_json::Value>,
    /// Cursor's tool result, a JSON *string* on `postToolUse` (kept a [`serde_json::Value`]
    /// so a non-string one still parses, then handled by shape).
    #[serde(default)]
    tool_output: Option<serde_json::Value>,
    /// Cursor's id for the tool call, pairing its pre and post reports.
    #[serde(default)]
    tool_use_id: Option<String>,
    /// Cursor's `postToolUseFailure` message, and what kind of failure it was.
    #[serde(default)]
    error_message: Option<String>,
    #[serde(default)]
    failure_type: Option<String>,
    /// Antigravity's nested tool call (`toolCall: { id, name, args }`).
    #[serde(default, rename = "toolCall")]
    tool_call: Option<AntigravityToolCall>,
    /// Antigravity's `PostToolUse` tool result (`result`).
    #[serde(default)]
    result: Option<serde_json::Value>,
    /// Antigravity's `PostToolUse` top-level error string (`error`).
    #[serde(default)]
    error: Option<String>,
}

/// The `ReportAgentActivity` request a tool-use hook's payload becomes.
///
/// Accepts Claude Code's `PreToolUse` / `PostToolUse` and Cursor's `preToolUse` /
/// `postToolUse` / `postToolUseFailure`, and reports every other event as nothing (they
/// carry no tool payload, so nothing is reported). The wire `event` is always the PascalCase
/// pair — that is the daemon's contract. `input_json` is the `tool_input` object serialized
/// to a JSON string; `result_json` is the `tool_response` serialized — or Cursor's
/// `tool_output` string parsed and re-serialized (empty on a pre, which has no result);
/// `is_error` / `error_message` are derived from the response; `tool_use_id` is the agent's
/// id for the call when it sends one.
pub fn agent_activity_request(
    hook_event_name: &str,
    stdin_json: &str,
    session_id: &str,
    hook_token: &str,
    os_user: &str,
) -> Option<ReportAgentActivityRequest> {
    // Cursor's failure hook fires *instead of* its post hook, so it closes the call's row.
    let event = match hook_event_name {
        "PreToolUse" | "preToolUse" => "PreToolUse",
        "PostToolUse" | "postToolUse" | "postToolUseFailure" => "PostToolUse",
        _ => return None,
    };

    // A malformed payload degrades to empty fields rather than failing the hook.
    let payload: HookToolPayload = serde_json::from_str(stdin_json).unwrap_or_default();
    let (tool_name, tool_input, tool_use_id) = extract_tool_fields(&payload);

    // A question tool (`AskUserQuestion`, `request_user_input`) is a question, not a tool
    // call, so neither of its hooks is reported as one: the question goes to the daemon by
    // `ReportSessionStatus` instead. Its `PreToolUse` would leave a pending call that a declined
    // question never completes, and so its `PostToolUse` would have nothing to pair with and
    // write an unpaired `completed` row under a fresh id. Nothing reads such a row.
    if tool_name.as_deref() == Some(ASK_USER_QUESTION_TOOL)
        || tool_name.as_deref() == Some(REQUEST_USER_INPUT_TOOL)
    {
        return None;
    }

    // Cursor's result is a JSON string; unparseable text degrades to itself, as on the daemon.
    let tool_result = parse_cursor_tool_output(payload.tool_output);
    let result = payload
        .tool_response
        .as_ref()
        .or(tool_result.as_ref())
        .or(payload.result.as_ref());
    let (is_error, error_message) = resolve_tool_error(
        hook_event_name,
        payload.error,
        payload.error_message,
        payload.failure_type,
        payload.tool_response.as_ref(),
        tool_result.as_ref(),
        payload.result.as_ref(),
    );
    let input_json = tool_input.map(|v| v.to_string()).unwrap_or_default();
    let result_json = result.map(|v| v.to_string()).unwrap_or_default();

    Some(ReportAgentActivityRequest {
        session_id: session_id.to_string(),
        hook_token: hook_token.to_string(),
        os_user: os_user.to_string(),
        event: event.to_string(),
        tool_name: tool_name.unwrap_or_default(),
        input_json,
        result_json,
        is_error,
        error_message,
        tool_use_id: tool_use_id.unwrap_or_default(),
    })
}

fn extract_tool_fields(
    payload: &HookToolPayload,
) -> (Option<String>, Option<serde_json::Value>, Option<String>) {
    let call = payload.tool_call.as_ref();
    let name = payload
        .tool_name
        .clone()
        .or_else(|| call.and_then(|c| c.name.clone()));
    let input = payload
        .tool_input
        .clone()
        .or_else(|| call.and_then(|c| c.args.clone()));
    let use_id = payload
        .tool_use_id
        .clone()
        .or_else(|| call.and_then(|c| c.id.clone()));
    (name, input, use_id)
}

fn parse_cursor_tool_output(tool_output: Option<serde_json::Value>) -> Option<serde_json::Value> {
    match tool_output {
        Some(serde_json::Value::String(text)) => {
            Some(serde_json::from_str(&text).unwrap_or(serde_json::Value::String(text)))
        }
        output => output,
    }
}

fn resolve_tool_error(
    hook_event_name: &str,
    antigravity_error: Option<String>,
    cursor_error_message: Option<String>,
    cursor_failure_type: Option<String>,
    tool_response: Option<&serde_json::Value>,
    tool_result: Option<&serde_json::Value>,
    antigravity_result: Option<&serde_json::Value>,
) -> (bool, String) {
    if hook_event_name == "postToolUseFailure" {
        return (
            true,
            cursor_error_message
                .or(cursor_failure_type)
                .unwrap_or_default(),
        );
    }
    if let Some(err) = antigravity_error.filter(|s| !s.trim().is_empty()) {
        return (true, err);
    }
    if tool_response.is_some() {
        return tool_response_error(tool_response);
    }
    if tool_result.is_some() {
        return cursor_tool_output_error(tool_result);
    }
    tool_response_error(antigravity_result)
}

/// Derive `(is_error, error_message)` from Cursor's parsed `tool_output`: a non-empty `error`
/// string, as on a Claude Code response — or the `isError` flag, which Cursor's redacted MCP
/// outputs carry with no message at all.
fn cursor_tool_output_error(tool_output: Option<&serde_json::Value>) -> (bool, String) {
    match tool_output
        .and_then(|v| v.get("error"))
        .and_then(|e| e.as_str())
        .filter(|s| !s.is_empty())
    {
        Some(err) => (true, err.to_string()),
        None => match tool_output
            .and_then(|v| v.get("isError"))
            .and_then(|v| v.as_bool())
        {
            Some(true) => (true, String::new()),
            _ => (false, String::new()),
        },
    }
}

/// Derive `(is_error, error_message)` from a Claude Code `tool_response`.
///
/// Claude Code has no single standardized error schema; the common convention is a response object
/// carrying a non-empty `error` string. Anything else is treated as a success.
fn tool_response_error(tool_response: Option<&serde_json::Value>) -> (bool, String) {
    match tool_response
        .and_then(|v| v.get("error"))
        .and_then(|e| e.as_str())
        .filter(|s| !s.is_empty())
    {
        Some(err) => (true, err.to_string()),
        None => (false, String::new()),
    }
}
