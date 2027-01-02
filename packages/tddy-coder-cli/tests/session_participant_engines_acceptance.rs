//! Acceptance: the coder's session participant over the engines its wiring hands it — a real exec
//! tool run against the worktree, and real shells in the session's terminals. Lives beside
//! `tddy-coder-cli`, the wiring that builds those engines.
//!
//! Run: `./test -p tddy-coder-cli --test session_participant_engines_acceptance`

use std::sync::Arc;

use prost::Message as _;
use tddy_coder::session_participant::terminal_manager::TerminalManager;
use tddy_coder::session_participant::terminal_session_service::CoderTerminalRoster;
use tddy_coder::session_participant::{
    session_service_entries, CoderSessionToolExecutor, SessionConnectionService, ToolDef,
    ToolExecutor, ToolOutcome,
};
use tddy_coder_cli::session_terminals::ServedRoster;
use tddy_coder_cli::ServiceSurfaces;
use tddy_rpc::{Code, RequestMetadata, RpcMessage, RpcResult};
use tddy_terminal_rpc::{TerminalKind, TerminalLaunch, TerminalRoster};
use tddy_terminal_rpc_interface::proto::terminal_session as pb;

const TERM_SID: &str = "sess-aaaaaaaa-0000-4000-8000-000000000001";
const TERM_TOKEN: &str = "caller-token";
/// A session this participant does not run — the id a misaddressed (or hostile) request names.
const ANOTHER_SID: &str = "sess-bbbbbbbb-0000-4000-8000-000000000002";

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
        terminal_manager: std::sync::Arc::new(TerminalManager::new(
            Arc::new(tddy_task_contract::MemTasks::new()),
            Arc::new(tddy_pty::NativePtySpawner),
        )),
        agent_activity_dir: worktree,
        presenter_events: None,
    }
}

#[tokio::test]
async fn coder_session_tool_executor_runs_a_real_read_after_write_against_the_worktree_root() {
    // Given — a tempdir worktree root and a real CoderSessionToolExecutor
    let dir = tempfile::tempdir().expect("tempdir");
    let root = dir.path().to_path_buf();
    let executor = CoderSessionToolExecutor {
        fs: tddy_fs_testing::disk_fs(),
        worktree_root: root.clone(),
        tasks: std::sync::Arc::new(tddy_task_contract::MemTasks::new()),
        session_id: "test-session".to_string(),
        toolcall_socket_path: None,
        session_dir: root.clone(),
        engine: Arc::new(tddy_tool_engine::EngineExecTools),
    };

    // When — Write a file via the executor seam
    let write_outcome = executor
        .execute(
            "Write",
            r#"{"path":"hello.txt","contents":"hi from coder"}"#,
        )
        .await;

    // Then — Write succeeds
    assert!(
        !write_outcome.is_error,
        "Write should succeed; got: {}",
        write_outcome.error_message
    );

    // And — Read returns the written contents
    let read_outcome = executor.execute("Read", r#"{"path":"hello.txt"}"#).await;
    assert!(
        !read_outcome.is_error,
        "Read should succeed; got: {}",
        read_outcome.error_message
    );
    let parsed: serde_json::Value = serde_json::from_str(&read_outcome.result_json).expect("json");
    assert_eq!(
        parsed.get("content").and_then(|v| v.as_str()),
        Some("hi from coder"),
        "Read should return the written contents; got: {}",
        read_outcome.result_json
    );
}

// ---------------------------------------------------------------------------
// Multiple terminals per session — the coder participant serves the
// terminal_id-addressed terminal RPCs (bash tabs) on
// `terminal_session.TerminalSessionService`, the coordinate `#unbundle` node 6 moved the family
// to. Exercised through the public `session_service_entries` → `RpcService::handle_rpc` seam.
// ---------------------------------------------------------------------------

/// The participant's terminal coordinate, over a session whose worktree is `tool_calls_path`.
fn a_terminal_entry(tool_calls_path: &std::path::Path) -> tddy_rpc::ServiceEntry {
    session_service_entries(
        a_service(tool_calls_path),
        &ServiceSurfaces::new(tddy_fs_testing::disk_fs()),
    )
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

#[tokio::test]
async fn start_terminal_session_returns_a_fresh_non_main_terminal_id() {
    // Given a session participant
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());

    // When the web opens a new terminal
    let req = a_start_request(TERM_SID, "", "");
    let resp = pb::StartTerminalSessionResponse::decode(
        &unary_ok(call(&entry, "StartTerminalSession", req.encode_to_vec()).await)[..],
    )
    .expect("decode StartTerminalSessionResponse");

    // Then it gets a fresh terminal id that is never the reserved "main"
    assert!(
        !resp.terminal_id.is_empty(),
        "a started terminal must have an id"
    );
    assert_ne!(
        resp.terminal_id, "main",
        "a started terminal must not reuse the reserved main id"
    );
}

#[tokio::test]
async fn list_terminal_sessions_includes_a_started_bash_terminal() {
    // Given a session participant with one started terminal
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());
    let start = a_start_request(TERM_SID, "", "");
    let started = pb::StartTerminalSessionResponse::decode(
        &unary_ok(call(&entry, "StartTerminalSession", start.encode_to_vec()).await)[..],
    )
    .expect("decode StartTerminalSessionResponse");

    // When the terminals are listed
    let list = pb::ListTerminalSessionsRequest {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
    };
    let listed = pb::ListTerminalSessionsResponse::decode(
        &unary_ok(call(&entry, "ListTerminalSessions", list.encode_to_vec()).await)[..],
    )
    .expect("decode ListTerminalSessionsResponse");

    // Then the started terminal appears, labelled as a bash shell
    let found = listed
        .terminals
        .iter()
        .find(|t| t.terminal_id == started.terminal_id)
        .expect("started terminal must be listed");
    assert_eq!(
        found.kind, "bash",
        "a started shell terminal is kind 'bash'"
    );
}

#[tokio::test]
async fn send_terminal_input_is_accepted_for_a_started_terminal() {
    // Given a session participant with one started terminal
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());
    let start = a_start_request(TERM_SID, "", "");
    let started = pb::StartTerminalSessionResponse::decode(
        &unary_ok(call(&entry, "StartTerminalSession", start.encode_to_vec()).await)[..],
    )
    .expect("decode StartTerminalSessionResponse");

    // When input is sent to that terminal
    let input = pb::SessionTerminalInput {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
        data: b"echo hi\n".to_vec(),
        terminal_id: started.terminal_id.clone(),
        control_token: String::new(),
        input_offset: 0,
        mode: pb::StreamReplayMode::Tail as i32,
        from_offset: 0,
        initial_cols: 0,
        initial_rows: 0,
        request_snapshot: false,
    };
    let result = call(&entry, "SendTerminalInput", input.encode_to_vec()).await;

    // Then it is accepted
    pb::SendTerminalInputResponse::decode(&unary_ok(result)[..])
        .expect("decode SendTerminalInputResponse");
}

#[tokio::test]
async fn stream_terminal_output_streams_a_started_shell_output() {
    // Given a session participant with a started bash terminal
    let dir = tempfile::tempdir().unwrap();
    let entry = a_terminal_entry(dir.path());
    let start = a_start_request(TERM_SID, "", "");
    let started = pb::StartTerminalSessionResponse::decode(
        &unary_ok(call(&entry, "StartTerminalSession", start.encode_to_vec()).await)[..],
    )
    .expect("decode StartTerminalSessionResponse");

    // When its output stream is opened and a command is sent
    let stream_req = pb::StreamTerminalOutputRequest {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
        terminal_id: started.terminal_id.clone(),
        initial_cols: 80,
        initial_rows: 24,
        mode: pb::StreamReplayMode::Tail as i32,
        from_offset: 0,
        control_token: String::new(),
    };
    let mut rx = match call(&entry, "StreamTerminalOutput", stream_req.encode_to_vec()).await {
        RpcResult::ServerStream(Ok(rx)) => rx,
        RpcResult::ServerStream(Err(status)) => {
            panic!(
                "StreamTerminalOutput stream open failed: {}",
                status.message()
            )
        }
        RpcResult::Unary(_) => panic!("StreamTerminalOutput must open a server stream, got unary"),
    };
    let input = pb::SessionTerminalInput {
        session_token: TERM_TOKEN.to_string(),
        session_id: TERM_SID.to_string(),
        data: b"echo tddy-marker\n".to_vec(),
        terminal_id: started.terminal_id.clone(),
        control_token: String::new(),
        input_offset: 0,
        mode: pb::StreamReplayMode::Tail as i32,
        from_offset: 0,
        initial_cols: 0,
        initial_rows: 0,
        request_snapshot: false,
    };
    unary_ok(call(&entry, "SendTerminalInput", input.encode_to_vec()).await);

    // Then the shell's echoed output is delivered on the stream
    let deadline = tokio::time::Instant::now() + std::time::Duration::from_secs(10);
    let mut seen = String::new();
    loop {
        let remaining = deadline.saturating_duration_since(tokio::time::Instant::now());
        assert!(
            !remaining.is_zero(),
            "timed out waiting for shell output; saw: {seen:?}"
        );
        match tokio::time::timeout(remaining, rx.recv()).await {
            Ok(Some(Ok(chunk))) => {
                let frame = pb::SessionTerminalOutput::decode(&chunk[..])
                    .expect("decode SessionTerminalOutput");
                seen.push_str(&String::from_utf8_lossy(&frame.data));
                if seen.contains("tddy-marker") {
                    break;
                }
            }
            Ok(Some(Err(status))) => panic!("stream errored: {}", status.message()),
            Ok(None) => panic!("stream closed before the marker; saw: {seen:?}"),
            Err(_) => panic!("timed out waiting for shell output; saw: {seen:?}"),
        }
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

/// A participant runs its own login shell and nothing else, and each other kind of tab is refused
/// in words of its own. A client shows them as they are, so the code and the whole text are pinned.
#[tokio::test]
async fn every_terminal_kind_but_the_login_shell_is_refused_in_the_participants_words() {
    // Given the participant's roster
    let dir = tempfile::tempdir().unwrap();
    let roster = ServedRoster(Arc::new(CoderTerminalRoster::new(Arc::new(a_service(
        dir.path(),
    )))));
    let named = || "warp-cli".to_string();
    let session = || "alpha".to_string();

    // When it is asked to start each other kind of terminal
    let mut refusals = Vec::new();
    for kind in [
        TerminalKind::Agent(named()),
        TerminalKind::TmuxWrappedAgent { agent: named() },
        TerminalKind::Tmux { session: session() },
        TerminalKind::TmuxNew { session: session() },
        TerminalKind::SandboxedShell,
        TerminalKind::SandboxedAgent { agent: named() },
        TerminalKind::TargetShell,
        TerminalKind::TargetAgent { agent: named() },
        TerminalKind::TargetTmux { session: session() },
        TerminalKind::TargetTmuxNew { session: session() },
        TerminalKind::TargetTmuxAgent { agent: named() },
    ] {
        let launch = TerminalLaunch {
            kind,
            login_shell: "/bin/sh".to_string(),
            os_user: "ada".to_string(),
            subject: "ada".to_string(),
        };
        let status = roster
            .start(TERM_SID, &launch)
            .await
            .expect_err("only the login shell starts");
        refusals.push((status.code(), status.message().to_string()));
    }

    // Then each is refused with its own code and text
    let agent = (
        Code::InvalidArgument,
        r#"this session's terminals run bash only, not "warp-cli""#,
    );
    let tmux = (
        Code::FailedPrecondition,
        "this session's terminals run bash only; tmux is not offered here",
    );
    let sandbox_tab = (
        Code::FailedPrecondition,
        "this session's terminals run bash only; a sandbox tab is not offered here",
    );
    let sandboxed_agent = (
        Code::FailedPrecondition,
        r#"this session's terminals run bash only; "warp-cli" in a sandbox tab is not offered here"#,
    );
    let target_tab = (
        Code::FailedPrecondition,
        "this session's terminals run bash only; a tab on a target is not offered here",
    );
    let target_agent = (
        Code::FailedPrecondition,
        r#"this session's terminals run bash only; "warp-cli" in a tab on a target is not offered here"#,
    );
    let target_tmux = (
        Code::FailedPrecondition,
        "this session's terminals run bash only; a tmux tab on a target is not offered here",
    );
    assert_eq!(
        refusals,
        [
            agent,
            agent,
            tmux,
            tmux,
            sandbox_tab,
            sandboxed_agent,
            target_tab,
            target_agent,
            target_tmux,
            target_tmux,
            target_tmux,
        ]
        .map(|(code, text)| (code, text.to_string()))
    );
}
