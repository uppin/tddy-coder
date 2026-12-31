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

// ---------------------------------------------------------------------------
// Multiple terminals per session — the coder participant serves the
// terminal_id-addressed terminal RPCs (bash tabs) on
// `terminal_session.TerminalSessionService`, the coordinate `#unbundle` node 6 moved the family
// to. Exercised through the public `session_service_entries` → `RpcService::handle_rpc` seam.
// ---------------------------------------------------------------------------

use prost::Message as _;
use tddy_rpc::{Code, RequestMetadata, RpcMessage, RpcResult};
use tddy_terminal_rpc::proto::terminal_session as pb;

const TERM_SID: &str = "sess-aaaaaaaa-0000-4000-8000-000000000001";
const TERM_TOKEN: &str = "caller-token";
/// A session this participant does not run — the id a misaddressed (or hostile) request names.
const ANOTHER_SID: &str = "sess-bbbbbbbb-0000-4000-8000-000000000002";

/// The participant's terminal coordinate, over a session whose worktree is `tool_calls_path`.
fn a_terminal_entry(tool_calls_path: &std::path::Path) -> tddy_rpc::ServiceEntry {
    crate::session_participant::session_service_entries(a_service(tool_calls_path))
        .into_iter()
        .find(|entry| entry.name == "terminal_session.TerminalSessionService")
        .expect("the participant registers a terminal coordinate")
}

/// Dispatch `method` at `entry`'s own registered coordinate, the way a transport does.
async fn call(entry: &tddy_rpc::ServiceEntry, method: &str, payload: Vec<u8>) -> RpcResult {
    let msg = RpcMessage::new(
        payload,
        RequestMetadata::over(tddy_rpc::RequestTransport::Direct),
    );
    entry.service.handle_rpc(entry.name, method, &msg).await
}

/// Unwrap a unary success payload, panicking with the status when the call errored or streamed.
fn unary_ok(result: RpcResult) -> Vec<u8> {
    match result {
        RpcResult::Unary(Ok(bytes)) => bytes,
        RpcResult::Unary(Err(status)) => {
            panic!(
                "expected a unary success, got error {:?}: {}",
                status.code(),
                status.message()
            )
        }
        RpcResult::ServerStream(_) => panic!("expected a unary success, got a server stream"),
    }
}

/// A `StartTerminalSession` request for `session_id` as the test token's user, of `kind` (empty: a
/// bash shell) and, for a `tmux` kind, attached to `tmux_session`.
fn a_start_request(
    session_id: &str,
    kind: &str,
    tmux_session: &str,
) -> pb::StartTerminalSessionRequest {
    pb::StartTerminalSessionRequest {
        session_token: TERM_TOKEN.to_string(),
        session_id: session_id.to_string(),
        control_token: String::new(),
        kind: kind.to_string(),
        tmux_session: tmux_session.to_string(),
        wrappers: Vec::new(),
    }
}

/// The session id a started terminal is *filed under* is this participant's, never one the caller
/// chose: it becomes the `session_id` of the PTY's registered task, the field auth scoping keys
/// on. So a request naming another session is refused rather than quietly served as this one —
/// which is also the answer the daemon's roster gives for a session it does not hold, and these
/// two servers exist to answer alike.
#[tokio::test]
async fn start_terminal_session_refuses_a_request_naming_another_session() {
    // Given a participant serving one session
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When a caller asks it to start a terminal for a different session
    let req = a_start_request(ANOTHER_SID, "", "");
    let result = call(&entry, "StartTerminalSession", req.encode_to_vec()).await;

    // Then it is refused, naming the session this participant does run
    let RpcResult::Unary(Err(status)) = result else {
        panic!("starting a terminal for another session must be refused");
    };
    assert_eq!(
        (status.code(), status.message()),
        (
            Code::FailedPrecondition,
            format!("this session participant runs session {TERM_SID}, not {ANOTHER_SID}").as_str()
        )
    );

    // And nothing was started under either name
    let listed = pb::ListTerminalSessionsResponse::decode(
        &unary_ok(
            call(
                &entry,
                "ListTerminalSessions",
                pb::ListTerminalSessionsRequest {
                    session_token: TERM_TOKEN.to_string(),
                    session_id: TERM_SID.to_string(),
                }
                .encode_to_vec(),
            )
            .await,
        )[..],
    )
    .expect("decode ListTerminalSessionsResponse");
    assert_eq!(
        listed
            .terminals
            .iter()
            .map(|t| t.terminal_id.as_str())
            .collect::<Vec<_>>(),
        Vec::<&str>::new(),
        "a refused start must leave the session with no terminals"
    );
}

/// A session participant runs no CLI harness registry, so its terminals are login shells only: a
/// start naming a harness is refused, never quietly answered with a shell the caller did not ask
/// for.
#[tokio::test]
async fn start_terminal_session_refuses_an_agent_kind() {
    // Given a session participant
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When the web asks it for a Warp terminal
    let req = a_start_request(TERM_SID, "warp-cli", "");
    let result = call(&entry, "StartTerminalSession", req.encode_to_vec()).await;

    // Then it is refused, saying what this session's terminals run
    let RpcResult::Unary(Err(status)) = result else {
        panic!("an agent terminal must be refused by a session participant");
    };
    assert_eq!(status.code(), Code::InvalidArgument);
    assert!(
        status.message().contains("bash only"),
        "{}",
        status.message()
    );
}

/// A tool session has no tmux server of its own to attach to, so a `tmux` terminal is refused
/// before anything spawns — never answered with a shell.
#[tokio::test]
async fn start_terminal_session_refuses_a_tmux_kind() {
    // Given a session participant
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When the web asks it for a tab attached to a tmux session
    let req = a_start_request(TERM_SID, "tmux", "alpha");
    let result = call(&entry, "StartTerminalSession", req.encode_to_vec()).await;

    // Then it is refused as a precondition this host does not meet
    let RpcResult::Unary(Err(status)) = result else {
        panic!("a tmux terminal must be refused by a session participant");
    };
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert!(status.message().contains("tmux"), "{}", status.message());
}

#[tokio::test]
async fn list_tmux_sessions_is_refused_by_a_tool_session() {
    // Given a session participant
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When the "+" menu asks it for the host's tmux sessions
    let req = pb::ListTmuxSessionsRequest {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
    };
    let result = call(&entry, "ListTmuxSessions", req.encode_to_vec()).await;

    // Then it is refused, saying tmux is not offered here
    let RpcResult::Unary(Err(status)) = result else {
        panic!("a tool session must refuse ListTmuxSessions");
    };
    assert_eq!(status.code(), Code::FailedPrecondition);
    assert!(status.message().contains("tmux"), "{}", status.message());
}

#[tokio::test]
async fn stop_terminal_session_rejects_the_main_terminal() {
    // Given a session participant
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When the web tries to stop the reserved main terminal
    let req = pb::StopTerminalSessionRequest {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
        terminal_id: "main".to_string(),
        control_token: String::new(),
    };
    let result = call(&entry, "StopTerminalSession", req.encode_to_vec()).await;

    // Then it is rejected with INVALID_ARGUMENT (main is stopped via Delete/Signal, not here)
    match result {
        RpcResult::Unary(Err(status)) => assert_eq!(
            status.code(),
            Code::InvalidArgument,
            "stopping the main terminal must be INVALID_ARGUMENT, got: {}",
            status.message()
        ),
        RpcResult::Unary(Ok(_)) => panic!("stopping the main terminal must not succeed"),
        RpcResult::ServerStream(_) => panic!("StopTerminalSession is unary"),
    }
}

#[tokio::test]
async fn stream_terminal_output_is_server_streaming() {
    // Given a session participant
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When an output stream is opened for a terminal
    let req = pb::StreamTerminalOutputRequest {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
        terminal_id: "main".to_string(),
        initial_cols: 80,
        initial_rows: 24,
        mode: pb::StreamReplayMode::Tail as i32,
        from_offset: 0,
        control_token: String::new(),
    };
    let result = call(&entry, "StreamTerminalOutput", req.encode_to_vec()).await;

    // Then the RPC is served as a server stream (not a unary / unimplemented reply)
    assert!(
        matches!(result, RpcResult::ServerStream(_)),
        "StreamTerminalOutput must be a server-streaming RPC"
    );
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
