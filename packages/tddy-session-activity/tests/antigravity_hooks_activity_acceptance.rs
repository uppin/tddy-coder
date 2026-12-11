//! Acceptance test: Antigravity camelCase hook payloads map to session status and agent activity.

use pretty_assertions::assert_eq;
use tddy_session_activity::hook_request::{agent_activity_request, session_status_request};

#[test]
fn antigravity_camel_case_hooks_map_to_session_status_and_agent_activity() {
    // Given
    let session_start_payload = r#"{"hookEventName":"SessionStart","conversationId":"conv-42","modelName":"gemini-3-pro","lastUserInput":"fix the build","transcriptPath":"/tmp/t.jsonl"}"#;
    let stop_payload = r#"{"hookEventName":"Stop","conversationId":"conv-42"}"#;
    let pre_tool_payload = r#"{"hookEventName":"PreToolUse","conversationId":"conv-42","toolCall":{"id":"call-1","name":"read_file","args":{"Path":"/tmp/a.rs"}}}"#;
    let post_tool_ok_payload = r#"{"hookEventName":"PostToolUse","conversationId":"conv-42","toolCall":{"id":"call-1","name":"read_file","args":{"Path":"/tmp/a.rs"}},"result":{"content":"ok"}}"#;
    let post_tool_err_payload = r#"{"hookEventName":"PostToolUse","conversationId":"conv-42","toolCall":{"id":"call-2","name":"run_command","args":{"CommandLine":"false"}},"error":"exit code 1"}"#;

    // When
    let start_req = session_status_request(
        "sess-1",
        "tok-1",
        "ada",
        "SessionStart",
        session_start_payload,
    )
    .expect("SessionStart produces ReportSessionStatusRequest");
    let stop_req = session_status_request("sess-1", "tok-1", "ada", "Stop", stop_payload)
        .expect("Stop produces ReportSessionStatusRequest");
    let pre_activity =
        agent_activity_request("PreToolUse", pre_tool_payload, "sess-1", "tok-1", "ada")
            .expect("PreToolUse produces ReportAgentActivityRequest");
    let post_ok_activity = agent_activity_request(
        "PostToolUse",
        post_tool_ok_payload,
        "sess-1",
        "tok-1",
        "ada",
    )
    .expect("PostToolUse success produces ReportAgentActivityRequest");
    let post_err_activity = agent_activity_request(
        "PostToolUse",
        post_tool_err_payload,
        "sess-1",
        "tok-1",
        "ada",
    )
    .expect("PostToolUse error produces ReportAgentActivityRequest");

    // Then
    assert_eq!(start_req.status, "Started");
    assert_eq!(start_req.hook_event_name, "SessionStart");
    assert_eq!(start_req.agent_conversation_id, "conv-42");
    assert_eq!(
        start_req
            .hook_fields
            .get("conversationId")
            .map(String::as_str),
        Some("conv-42")
    );
    assert_eq!(
        start_req.hook_fields.get("modelName").map(String::as_str),
        Some("gemini-3-pro")
    );
    assert_eq!(
        start_req
            .hook_fields
            .get("lastUserInput")
            .map(String::as_str),
        Some("fix the build")
    );

    assert_eq!(stop_req.status, "Done");
    assert_eq!(stop_req.hook_event_name, "Stop");
    assert_eq!(stop_req.agent_conversation_id, "conv-42");

    assert_eq!(pre_activity.event, "PreToolUse");
    assert_eq!(pre_activity.tool_name, "read_file");
    assert_eq!(pre_activity.tool_use_id, "call-1");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&pre_activity.input_json)
            .expect("PreToolUse input_json is JSON"),
        serde_json::json!({"Path": "/tmp/a.rs"})
    );
    assert!(!pre_activity.is_error);

    assert_eq!(post_ok_activity.event, "PostToolUse");
    assert_eq!(post_ok_activity.tool_name, "read_file");
    assert_eq!(post_ok_activity.tool_use_id, "call-1");
    assert!(!post_ok_activity.is_error);
    assert_eq!(post_ok_activity.error_message, "");
    assert_eq!(
        serde_json::from_str::<serde_json::Value>(&post_ok_activity.result_json)
            .expect("PostToolUse result_json is JSON"),
        serde_json::json!({"content": "ok"})
    );

    assert_eq!(post_err_activity.event, "PostToolUse");
    assert_eq!(post_err_activity.tool_name, "run_command");
    assert_eq!(post_err_activity.tool_use_id, "call-2");
    assert!(post_err_activity.is_error);
    assert_eq!(post_err_activity.error_message, "exit code 1");
}
