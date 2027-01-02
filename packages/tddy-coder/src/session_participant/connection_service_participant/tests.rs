#![cfg(test)]
//! Unit tests for `SessionConnectionService` — list_exec_tools returns a non-empty catalog;
//! execute_tool records a tool-call entry; claim_terminal_control grants the session's own
//! terminal.
//!
//! `DeleteSession` / `SignalSession` are intentionally NOT served here (daemon-direct) — see the
//! module doc.

use super::{SessionConnectionService, ToolDef, ToolExecutor, ToolOutcome};
use std::sync::Arc;

/// Fake executor returning a canned success result.
struct FakeExecutor;
#[async_trait::async_trait]
impl ToolExecutor for FakeExecutor {
    async fn execute(&self, _tool_name: &str, _args_json: &str) -> ToolOutcome {
        ToolOutcome {
            result_json: r#"{"ok":true}"#.to_string(),
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        }
    }
}

fn a_service(tool_calls_path: &std::path::Path) -> SessionConnectionService {
    // Terminals spawn in a real worktree. The entry-based tests pass a directory as
    // `tool_calls_path` (the tempdir itself); the file-based tests pass a path inside it. Point the
    // worktree at whichever directory the tempdir represents so started shells have a valid cwd.
    let worktree = if tool_calls_path.is_dir() {
        tool_calls_path.to_path_buf()
    } else {
        tool_calls_path
            .parent()
            .map(std::path::Path::to_path_buf)
            .unwrap_or_else(|| std::path::PathBuf::from("."))
    };
    SessionConnectionService {
        fs: tddy_fs_testing::disk_fs(),
        session_id: "sess-aaaaaaaa-0000-4000-8000-000000000001".to_string(),
        session_token: "caller-token".to_string(),
        tool_calls_path: tool_calls_path.to_path_buf(),
        tools: vec![ToolDef {
            name: "Echo".to_string(),
            description: "Echo a message".to_string(),
            input_schema_json: r#"{"type":"object"}"#.to_string(),
        }],
        executor: std::sync::Arc::new(FakeExecutor),
        worktree: worktree.clone(),
        terminal_manager: std::sync::Arc::new(
            crate::session_participant::terminal_manager::TerminalManager::new(
                Arc::new(tddy_task_contract::MemTasks::new()),
                Arc::new(crate::session_participant::UnusedPtySpawner),
            ),
        ),
        agent_activity_dir: worktree,
        presenter_events: None,
    }
}

#[tokio::test]
async fn list_exec_tools_returns_a_non_empty_catalog() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let service = a_service(dir.path());

    // When
    let tools = service.list_exec_tools();

    // Then
    assert!(
        !tools.is_empty(),
        "session participant must expose a non-empty tool catalog"
    );
    assert_eq!(tools[0].name, "Echo");
}

#[tokio::test]
async fn execute_tool_appends_a_tool_calls_entry_and_returns_a_success_result() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("tool-calls.jsonl");
    let service = a_service(&path);

    // When
    let result = service.execute_tool("Echo", r#"{"message":"hi"}"#).await;

    // Then — the call returns a non-error result and records a schema-compatible tool-call line
    assert!(
        !result.is_error,
        "ExecuteTool must succeed; error='{}'",
        result.error_message
    );
    assert!(
        !result.result_json.is_empty(),
        "ExecuteTool must return a result_json"
    );
    let logged = std::fs::read_to_string(&path).unwrap_or_default();
    assert!(
        logged.contains(r#""tool_name":"Echo""#),
        "ExecuteTool must append a ToolCallRecord with tool_name; got: {logged}"
    );
}

#[tokio::test]
async fn coder_session_tool_catalog_lists_every_shared_engine_tool() {
    // Given — the shared catalog
    let shared = tddy_tool_engine_api::api::catalog::tool_catalog();
    let catalog = super::coder_session_tool_catalog();

    // Then — the coder catalog mirrors the shared engine catalog (names + schemas preserved)
    assert_eq!(catalog.len(), shared.len(), "catalog length must match");
    for (got, want) in catalog.iter().zip(shared.iter()) {
        assert_eq!(got.name, want.name);
        assert_eq!(got.description, want.description);
        assert_eq!(got.input_schema_json, want.input_schema_json);
    }
}

#[tokio::test]
async fn claim_terminal_control_grants_control_for_the_sessions_own_terminal() {
    // Given
    let dir = tempfile::tempdir().unwrap();
    let service = a_service(dir.path());

    // When
    let result = service.claim_terminal_control("test-screen", false);

    // Then
    assert!(
        result.granted,
        "session participant must grant control of its own terminal"
    );
    assert!(
        !result.control_token.is_empty(),
        "grant must include a control token"
    );
}
