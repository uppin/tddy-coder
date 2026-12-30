//! The hook payload-to-request mapping (moved to the crate's interface), pinned through the
//! implementation's re-export so every old path keeps resolving.

use pretty_assertions::assert_eq;
use rstest::rstest;
use tddy_service_interface::proto::activity::ReportAgentActivityRequest;
use tddy_session_activity::hook_request::agent_activity_request;

const SESSION_ID: &str = "cursor-session-1";
const HOOK_TOKEN: &str = "tok-cursor-1";
const OS_USER: &str = "dev";

/// Map a hook stdin JSON to an agent-activity request with the standard test identity.
fn map(hook_event_name: &str, stdin_json: &str) -> Option<ReportAgentActivityRequest> {
    agent_activity_request(hook_event_name, stdin_json, SESSION_ID, HOOK_TOKEN, OS_USER)
}

/// Cursor's `preToolUse` carries `tool_name` + `tool_input` and the call's `tool_use_id`,
/// so it maps to a `PreToolUse` report naming that id, with no result yet.
#[test]
fn cursor_pre_tool_use_maps_to_a_pre_report_naming_the_tools_id() {
    // Given
    let stdin_json = r#"{"hook_event_name":"preToolUse","tool_name":"Shell","tool_input":{"command":"ls"},"tool_use_id":"tool-1","cwd":"/repo"}"#;

    // When
    let req = map("preToolUse", stdin_json).expect("preToolUse must produce a request");

    // Then
    assert_eq!(req.event, "PreToolUse");
    assert_eq!(req.tool_name, "Shell");
    assert_eq!(req.input_json, r#"{"command":"ls"}"#);
    assert_eq!(req.result_json, "");
    assert_eq!(req.tool_use_id, "tool-1");
    assert!(!req.is_error);
    assert_eq!(req.session_id, SESSION_ID);
    assert_eq!(req.hook_token, HOOK_TOKEN);
    assert_eq!(req.os_user, OS_USER);
}

/// Cursor's `postToolUse` carries the result as `tool_output`, a JSON *string*: it is
/// parsed into the report's `result_json`, and the call's `tool_use_id` pairs it with
/// its pre.
#[test]
fn cursor_post_tool_use_parses_the_string_tool_output_into_the_result() {
    // Given — the payload shape of Cursor's docs and of a captured `ls` run
    let stdin_json = r#"{"hook_event_name":"postToolUse","tool_name":"Shell","tool_input":{"command":"ls"},"tool_output":"{\"output\":\"src\\n\",\"exitCode\":0}","tool_use_id":"tool-1","duration":869.285}"#;

    // When
    let req = map("postToolUse", stdin_json).expect("postToolUse must produce a request");

    // Then
    assert_eq!(req.event, "PostToolUse");
    assert_eq!(req.tool_name, "Shell");
    // Compared as values: key order depends on whether a build unifies serde_json's `preserve_order`.
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&req.result_json).expect("a JSON result"),
        serde_json::json!({"exitCode": 0, "output": "src\n"})
    );
    assert_eq!(req.tool_use_id, "tool-1");
    assert!(!req.is_error);
    assert_eq!(req.error_message, "");
}

/// Cursor's `postToolUseFailure` fires *instead of* `postToolUse` when the tool fails,
/// times out or is denied: it maps to an error `PostToolUse` report for the same
/// `tool_use_id`, carrying the failure's message.
#[test]
fn cursor_post_tool_use_failure_maps_to_an_error_post_for_the_tools_id() {
    // Given
    let stdin_json = r#"{"hook_event_name":"postToolUseFailure","tool_name":"Shell","tool_input":{"command":"npm test"},"tool_use_id":"tool-9","error_message":"Command timed out after 30s","failure_type":"timeout","duration":5000,"is_interrupt":false}"#;

    // When
    let req =
        map("postToolUseFailure", stdin_json).expect("postToolUseFailure must produce a request");

    // Then
    assert_eq!(req.event, "PostToolUse");
    assert_eq!(req.tool_name, "Shell");
    assert_eq!(req.input_json, r#"{"command":"npm test"}"#);
    assert_eq!(req.tool_use_id, "tool-9");
    assert!(req.is_error);
    assert_eq!(req.error_message, "Command timed out after 30s");
}

/// Cursor's shell, MCP, file-edit and response hooks fire *alongside* `preToolUse` /
/// `postToolUse` for the same tool call (or carry no tool payload at all), so none is
/// reported as a tool call: each would duplicate — or invent — a row.
#[rstest]
#[case::before_shell_execution(
    "beforeShellExecution",
    r#"{"hook_event_name":"beforeShellExecution","command":"ls","cwd":"/repo"}"#
)]
#[case::after_shell_execution(
    "afterShellExecution",
    r#"{"hook_event_name":"afterShellExecution","command":"ls","output":"src","duration":12}"#
)]
#[case::before_mcp_execution(
    "beforeMCPExecution",
    r#"{"hook_event_name":"beforeMCPExecution","tool_name":"read","tool_input":"{}","mcp_server_name":"docs"}"#
)]
#[case::after_mcp_execution(
    "afterMCPExecution",
    r#"{"hook_event_name":"afterMCPExecution","tool_name":"read","tool_input":"{}","mcp_server_name":"docs","result_json":"{}","duration":12}"#
)]
#[case::after_file_edit(
    "afterFileEdit",
    r#"{"hook_event_name":"afterFileEdit","file_path":"/repo/src/main.rs","edits":[]}"#
)]
#[case::after_agent_response(
    "afterAgentResponse",
    r#"{"hook_event_name":"afterAgentResponse","text":"done"}"#
)]
fn cursor_execution_and_response_hooks_are_not_reported_as_tool_calls(
    #[case] event: &str,
    #[case] stdin_json: &str,
) {
    // When
    let request = map(event, stdin_json);

    // Then
    assert_eq!(request, None, "{event} must not be reported as a tool call");
}

/// A `tool_output` that is not JSON degrades to its text, as an unparseable Claude
/// response degrades on the daemon: the row keeps what the tool said.
#[test]
fn an_unparseable_tool_output_degrades_to_its_text() {
    // Given
    let stdin_json = r#"{"hook_event_name":"postToolUse","tool_name":"Shell","tool_input":{"command":"ls"},"tool_output":"not json{{","tool_use_id":"tool-2"}"#;

    // When
    let req = map("postToolUse", stdin_json).expect("postToolUse must produce a request");

    // Then
    assert_eq!(req.result_json, r#""not json{{""#);
    assert_eq!(req.tool_use_id, "tool-2");
    assert!(!req.is_error);
}

/// A `tool_output` flagging `isError` is reported as an error, even with no message —
/// Cursor's redacted MCP outputs carry only the flag.
#[test]
fn a_tool_output_flagging_is_error_is_reported_as_an_error() {
    // Given
    let stdin_json = r#"{"hook_event_name":"postToolUse","tool_name":"MCP:read","tool_input":{},"tool_output":"{\"redacted\":true,\"isError\":true}","tool_use_id":"tool-3"}"#;

    // When
    let req = map("postToolUse", stdin_json).expect("postToolUse must produce a request");

    // Then
    assert!(req.is_error);
    assert_eq!(req.error_message, "");
    assert_eq!(req.tool_use_id, "tool-3");
}

/// A malformed payload degrades to empty fields rather than failing the hook, as a
/// Claude Code one does.
#[test]
fn a_malformed_cursor_payload_degrades_to_empty_fields() {
    // When
    let req = map("preToolUse", "{broken").expect("a malformed payload still maps");

    // Then
    assert_eq!(req.event, "PreToolUse");
    assert_eq!(req.tool_name, "");
    assert_eq!(req.input_json, "");
    assert_eq!(req.tool_use_id, "");
}

#[test]
fn antigravity_camel_case_pre_and_post_tool_use_map_to_agent_activity() {
    // Given
    let pre_json = r#"{"hookEventName":"PreToolUse","conversationId":"conv-9","toolCall":{"id":"call-1","name":"read_file","args":{"Path":"/tmp/a.rs"}}}"#;
    let post_json = r#"{"hookEventName":"PostToolUse","conversationId":"conv-9","toolCall":{"id":"call-1","name":"read_file","args":{"Path":"/tmp/a.rs"}},"result":{"content":"ok"}}"#;

    // When
    let pre = map("PreToolUse", pre_json).expect("PreToolUse produces a request");
    let post = map("PostToolUse", post_json).expect("PostToolUse produces a request");

    // Then
    assert_eq!(pre.event, "PreToolUse");
    assert_eq!(pre.tool_name, "read_file");
    assert_eq!(pre.tool_use_id, "call-1");
    assert_eq!(pre.input_json, r#"{"Path":"/tmp/a.rs"}"#);
    assert!(!pre.is_error);

    assert_eq!(post.event, "PostToolUse");
    assert_eq!(post.tool_name, "read_file");
    assert_eq!(post.tool_use_id, "call-1");
    assert_eq!(post.result_json, r#"{"content":"ok"}"#);
    assert!(!post.is_error);
}

#[test]
fn antigravity_post_tool_use_top_level_error_takes_precedence() {
    // Given
    let stdin_json = r#"{"hookEventName":"PostToolUse","toolCall":{"id":"call-2","name":"run_command","args":{"CommandLine":"false"}},"error":"exit code 1"}"#;

    // When
    let req = map("PostToolUse", stdin_json).expect("PostToolUse error produces a request");

    // Then
    assert!(req.is_error);
    assert_eq!(req.error_message, "exit code 1");
    assert_eq!(req.tool_use_id, "call-2");
}

#[test]
fn antigravity_question_tool_in_tool_call_is_not_reported_as_agent_activity() {
    // Given
    let stdin_json = r#"{"hookEventName":"PreToolUse","toolCall":{"id":"call-q","name":"AskUserQuestion","args":{"questions":[]}}}"#;

    // When
    let req = map("PreToolUse", stdin_json);

    // Then
    assert_eq!(req, None);
}
