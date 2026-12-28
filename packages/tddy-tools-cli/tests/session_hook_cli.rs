//! CLI integration tests for `tddy-tools session-hook`.
//!
//! These tests validate the subcommand surface, fail-quiet contract, and argument
//! parsing. No real daemon is required — failure or unreachability must always exit 0.

use assert_cmd::Command;

/// Build a `tddy-tools` command with TDDY_SOCKET cleared so it never
/// accidentally hits a live session relay in the test environment.

/// The sandbox `:api`'s short tool-IPC socket path for `tag`, over the canonical per-user temp dir
/// the disk filesystem answers — what `tddy_sandbox::short_ipc_socket_path_on` was.
fn short_ipc_socket_path_on(fs: &dyn tddy_fs_contract::Fs, tag: &str) -> std::path::PathBuf {
    let temp_dir = fs
        .canonicalize(&std::env::temp_dir())
        .unwrap_or_else(|_| std::env::temp_dir());
    tddy_sandbox_api::api::SandboxSpec::short_ipc_socket_path(|| temp_dir, tag)
}

fn tddy_tools_bin() -> Command {
    let mut cmd = assert_cmd::Command::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_tddy-tools"
    )));
    cmd.env_remove("TDDY_SOCKET");
    cmd
}

/// `session-hook` (or its kebab alias) must appear in the top-level `--help` output so
/// operators can discover it.
#[test]
fn session_hook_appears_in_help() {
    // When / Then
    tddy_tools_bin()
        .arg("--help")
        .assert()
        .success()
        .stdout(predicates::str::contains("session-hook"));
}

/// `session-hook --help` must describe all required and optional flags.
#[test]
fn session_hook_help_lists_required_flags() {
    // When
    let output = tddy_tools_bin()
        .args(["session-hook", "--help"])
        .output()
        .expect("failed to run tddy-tools session-hook --help");

    // Then
    let combined = format!(
        "{}{}",
        String::from_utf8_lossy(&output.stdout),
        String::from_utf8_lossy(&output.stderr),
    );
    assert!(
        combined.contains("--session"),
        "help must mention --session: {combined}"
    );
    assert!(
        combined.contains("--daemon"),
        "help must mention --daemon: {combined}"
    );
    assert!(
        combined.contains("--os-user"),
        "help must mention --os-user: {combined}"
    );
    assert!(
        combined.contains("--hook-token"),
        "help must mention --hook-token: {combined}"
    );
    assert!(
        combined.contains("--event"),
        "help must mention --event: {combined}"
    );
}

/// Running `session-hook` without `--session` must exit with clap error code 2.
#[test]
fn session_hook_requires_session_flag() {
    // When / Then
    tddy_tools_bin()
        .args([
            "session-hook",
            "--daemon",
            "http://127.0.0.1:8899",
            "--os-user",
            "testuser",
            "--hook-token",
            "tok-abc",
            "--event",
            "Stop",
        ])
        .write_stdin(r#"{"hook_event_name":"Stop"}"#)
        .assert()
        .code(2);
}

/// When stdin carries an unknown/no-op event (`PreToolUse`) and the daemon URL is
/// unroutable, the process must still exit 0 — the hook must never block Claude.
///
/// This exercises the short-circuit path: the event maps to `None`, so no network
/// call is attempted at all.
#[test]
fn session_hook_noop_event_exits_zero_without_daemon() {
    // When / Then
    tddy_tools_bin()
        .args([
            "session-hook",
            "--session",
            "test-session-noop-1",
            "--daemon",
            "http://127.0.0.1:1", // unroutable port
            "--os-user",
            "testuser",
            "--hook-token",
            "tok-noop",
            "--event",
            "PreToolUse",
        ])
        .write_stdin(r#"{"hook_event_name":"PreToolUse","session_id":"test-session-noop-1"}"#)
        .assert()
        .success(); // exit 0 — fail-quiet contract
}

/// When stdin carries Cursor `sessionStart` (maps to `Started`) but the daemon is unreachable,
/// the process must still exit 0 — fail-quiet contract.
#[test]
fn session_hook_cursor_session_start_unreachable_daemon_exits_zero() {
    // When / Then
    tddy_tools_bin()
        .args([
            "session-hook",
            "--session",
            "cursor-session-start-1",
            "--daemon",
            "http://127.0.0.1:1",
            "--os-user",
            "testuser",
            "--hook-token",
            "tok-cursor-start",
        ])
        .write_stdin(r#"{"hook_event_name":"sessionStart","session_id":"cursor-session-start-1"}"#)
        .assert()
        .success();
}

/// Cursor `beforeSubmitPrompt` maps to `Running`; fail-quiet even when daemon is down.
#[test]
fn session_hook_cursor_before_submit_prompt_unreachable_daemon_exits_zero() {
    tddy_tools_bin()
        .args([
            "session-hook",
            "--session",
            "cursor-session-running-1",
            "--daemon",
            "http://127.0.0.1:1",
            "--os-user",
            "testuser",
            "--hook-token",
            "tok-cursor-running",
        ])
        .write_stdin(
            r#"{"hook_event_name":"beforeSubmitPrompt","session_id":"cursor-session-running-1"}"#,
        )
        .assert()
        .success();
}

/// Cursor `stop` maps to `Done`; stdin `hook_event_name` is used without `--event`.
#[test]
fn session_hook_cursor_stop_unreachable_daemon_exits_zero() {
    tddy_tools_bin()
        .args([
            "session-hook",
            "--session",
            "cursor-session-stop-1",
            "--daemon",
            "http://127.0.0.1:1",
            "--os-user",
            "testuser",
            "--hook-token",
            "tok-cursor-stop",
        ])
        .write_stdin(r#"{"hook_event_name":"stop","session_id":"cursor-session-stop-1"}"#)
        .assert()
        .success();
}

/// When stdin carries a `SessionStart` event (maps to `Started`) but the daemon is
/// unreachable, the process must still exit 0.
///
/// This exercises the fail-quiet contract on the network-call path: the RPC fails but
/// the hook must never propagate the error upward (it would block Claude Code).
#[test]
fn session_hook_unreachable_daemon_exits_zero() {
    // When / Then
    tddy_tools_bin()
        .args([
            "session-hook",
            "--session",
            "test-session-unreachable-1",
            "--daemon",
            "http://127.0.0.1:1", // port 1 is always closed
            "--os-user",
            "testuser",
            "--hook-token",
            "tok-unreachable",
            "--event",
            "SessionStart",
        ])
        .write_stdin(
            r#"{"hook_event_name":"SessionStart","session_id":"test-session-unreachable-1"}"#,
        )
        .assert()
        .success(); // exit 0 — fail-quiet contract even on connection error
}

// ---------------------------------------------------------------------------
// Which coordinate the two reports are posted to
//
// The fail-quiet contract above makes every assertion in this file blind to the URL: the hook
// exits 0 whether the daemon answered, refused or was never there. So a coordinate that no
// service answers any more — `#unbundle` node 7 moved both methods off
// `the pre-unbundle monolithic RPC coordinate` — would leave every test here green while session status, the
// attention alerts read off it and every agent-activity row silently stopped.
//
// These tests close that by serving the **real** `/rpc/{service}/{method}` router with the
// activity service mounted at its own name and nothing else. `MultiRpcService` refuses an
// unmounted service, exactly as the daemon does, so a hook posting to any other coordinate
// records nothing and the assertion fails.
// ---------------------------------------------------------------------------

use std::sync::{Arc, Mutex};

use prost::Message as _;
use tddy_rpc::{MultiRpcService, RpcBridge, RpcMessage, RpcResult, RpcService, ServiceEntry};
use tddy_service::proto::activity::{ReportAgentActivityRequest, ReportSessionStatusRequest};

/// One call the served coordinate answered: the method name the router dispatched and the body it
/// carried.
type RecordedCall = (String, Vec<u8>);

/// An `activity.ActivityService` that answers every method with an empty response and keeps what it
/// was asked. The bodies are kept, not just the method names: a report that reached the right
/// coordinate carrying nobody's session is not a report that landed.
struct RecordingActivityService {
    calls: Arc<Mutex<Vec<RecordedCall>>>,
}

#[async_trait::async_trait]
impl RpcService for RecordingActivityService {
    async fn handle_rpc(&self, _service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        self.calls
            .lock()
            .expect("recorded calls")
            .push((method.to_string(), message.payload.clone()));
        // Both methods answer with an empty message, so an empty body is the real response shape.
        RpcResult::Unary(Ok(Vec::new()))
    }
}

/// A daemon-shaped `/rpc` surface on an ephemeral loopback port, serving **only**
/// `activity.ActivityService`. Dropping it stops accepting connections.
struct AnActivityEndpoint {
    base_url: String,
    calls: Arc<Mutex<Vec<RecordedCall>>>,
    serving: tokio::task::JoinHandle<()>,
}

impl AnActivityEndpoint {
    async fn start() -> Self {
        let calls: Arc<Mutex<Vec<RecordedCall>>> = Arc::new(Mutex::new(Vec::new()));
        let router = tddy_connectrpc::connect_router(RpcBridge::new(MultiRpcService::new(vec![
            ServiceEntry {
                name: tddy_service::session_activity::ACTIVITY_SERVICE,
                service: Arc::new(RecordingActivityService {
                    calls: Arc::clone(&calls),
                }) as Arc<dyn RpcService>,
            },
        ])));
        let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
            .await
            .expect("bind the activity endpoint");
        let base_url = format!(
            "http://{}",
            listener.local_addr().expect("activity endpoint local addr")
        );
        let serving = tokio::spawn(async move {
            // Not swallowed: every assertion in this suite reads "the hook reached no such
            // coordinate" from an endpoint that recorded no call. A harness that failed to serve
            // records none either, and would be reported as a coordinate bug.
            axum::serve(listener, router)
                .await
                .expect("the activity endpoint served");
        });
        Self {
            base_url,
            calls,
            serving,
        }
    }

    /// The body the endpoint was asked `method` with, or `None` when it was never asked — which is
    /// what a hook posting to another coordinate leaves behind.
    fn body_of(&self, method: &str) -> Option<Vec<u8>> {
        recorded_body(&self.calls, method)
    }

    fn methods(&self) -> Vec<String> {
        recorded_methods(&self.calls)
    }
}

/// The body `calls` recorded for `method`, or `None` when it was never asked.
fn recorded_body(calls: &Mutex<Vec<RecordedCall>>, method: &str) -> Option<Vec<u8>> {
    calls
        .lock()
        .expect("recorded calls")
        .iter()
        .find(|(name, _)| name == method)
        .map(|(_, body)| body.clone())
}

/// Every method `calls` recorded, in the order asked.
fn recorded_methods(calls: &Mutex<Vec<RecordedCall>>) -> Vec<String> {
    calls
        .lock()
        .expect("recorded calls")
        .iter()
        .map(|(name, _)| name.clone())
        .collect()
}

impl Drop for AnActivityEndpoint {
    fn drop(&mut self) {
        self.serving.abort();
    }
}

/// Run `session-hook` against `daemon`, feeding it `stdin_json`. Blocking, so it runs off the
/// reactor: the endpoint under test is served by this same runtime.
async fn run_session_hook_against(daemon: &str, session: &str, stdin_json: &str) {
    run_session_hook_reaching(vec!["--daemon".into(), daemon.into()], session, stdin_json).await;
}

/// Run `session-hook` with `daemon_args` naming the daemon, feeding it `stdin_json`. Blocking, so
/// it runs off the reactor: the endpoint under test is served by this same runtime.
async fn run_session_hook_reaching(daemon_args: Vec<String>, session: &str, stdin_json: &str) {
    let session = session.to_string();
    let stdin_json = stdin_json.to_string();
    tokio::task::spawn_blocking(move || {
        tddy_tools_bin()
            .args(["session-hook", "--session", &session])
            .args(&daemon_args)
            .args(["--os-user", "testuser", "--hook-token", "tok-coordinate"])
            .write_stdin(stdin_json)
            .assert()
            .success();
    })
    .await
    .expect("the session-hook subprocess ran to completion");
}

/// A `PostToolUse` hook raises **both** reports — it maps to the `executing_tool` status and
/// carries a tool payload — so one run proves both call sites address the coordinate the daemon
/// serves. Each body is decoded, because a request that arrived empty would be a row about no
/// session at all.
#[tokio::test]
async fn posts_both_hook_reports_to_the_activity_service_the_daemon_serves() {
    // Given a daemon-shaped /rpc surface serving activity.ActivityService and nothing else
    let endpoint = AnActivityEndpoint::start().await;

    // When a PostToolUse hook fires against it
    run_session_hook_against(
        &endpoint.base_url,
        "coordinate-session-1",
        r#"{"hook_event_name":"PostToolUse","session_id":"coordinate-session-1","tool_name":"Bash","tool_input":{"command":"cargo build"},"tool_response":{"stdout":"done"}}"#,
    )
    .await;

    // Then the status report landed there, naming the session it was run for
    let status_body = endpoint.body_of("ReportSessionStatus").unwrap_or_else(|| {
        panic!(
            "ReportSessionStatus never reached activity.ActivityService; the endpoint was asked \
             for {:?}. A hook posting to a coordinate nothing serves fails silently — it exits 0 \
             either way",
            endpoint.methods()
        )
    });
    let status = ReportSessionStatusRequest::decode(&status_body[..])
        .expect("decode the ReportSessionStatusRequest the hook posted");
    assert_eq!(status.session_id, "coordinate-session-1");
    assert_eq!(status.status, "ExecutingTool");

    // …and so did the agent-activity report, carrying the tool the hook fired for
    let activity_body = endpoint.body_of("ReportAgentActivity").unwrap_or_else(|| {
        panic!(
            "ReportAgentActivity never reached activity.ActivityService; the endpoint was asked \
             for {:?}",
            endpoint.methods()
        )
    });
    let activity = ReportAgentActivityRequest::decode(&activity_body[..])
        .expect("decode the ReportAgentActivityRequest the hook posted");
    assert_eq!(activity.session_id, "coordinate-session-1");
    assert_eq!(activity.event, "PostToolUse");
    assert_eq!(activity.tool_name, "Bash");
}

/// A Cursor `postToolUse` hook raises **both** reports too: the `ExecutingTool` status
/// and the tool call's row — carrying Cursor's `tool_use_id` so the daemon pairs it with
/// its `preToolUse`, and the parsed `tool_output` string as the result.
#[tokio::test]
async fn a_cursor_post_tool_use_hook_posts_its_tool_call_with_the_tools_id() {
    // Given a daemon-shaped /rpc surface serving activity.ActivityService and nothing else
    let endpoint = AnActivityEndpoint::start().await;

    // When a Cursor postToolUse hook fires against it
    run_session_hook_against(
        &endpoint.base_url,
        "cursor-coordinate-1",
        r#"{"hook_event_name":"postToolUse","tool_name":"Shell","tool_input":{"command":"ls"},"tool_output":"{\"output\":\"src\",\"exitCode\":0}","tool_use_id":"tool-1","cwd":"/repo"}"#,
    )
    .await;

    // Then the status report landed, moving the session
    let status_body = endpoint.body_of("ReportSessionStatus").unwrap_or_else(|| {
        panic!(
            "ReportSessionStatus never reached activity.ActivityService; the endpoint was asked \
             for {:?}",
            endpoint.methods()
        )
    });
    let status = ReportSessionStatusRequest::decode(&status_body[..])
        .expect("decode the ReportSessionStatusRequest the hook posted");
    assert_eq!(status.session_id, "cursor-coordinate-1");
    assert_eq!(status.status, "ExecutingTool");

    // …and so did the agent-activity report, naming the agent's id for the call
    let activity_body = endpoint.body_of("ReportAgentActivity").unwrap_or_else(|| {
        panic!(
            "ReportAgentActivity never reached activity.ActivityService; the endpoint was asked \
             for {:?}",
            endpoint.methods()
        )
    });
    let activity = ReportAgentActivityRequest::decode(&activity_body[..])
        .expect("decode the ReportAgentActivityRequest the hook posted");
    assert_eq!(activity.session_id, "cursor-coordinate-1");
    assert_eq!(activity.event, "PostToolUse");
    assert_eq!(activity.tool_name, "Shell");
    assert_eq!(activity.tool_use_id, "tool-1");
    // Compared as values: the key order of the rendering depends on serde_json's `preserve_order`, which Cargo's
    // feature unification and Bazel's resolution do not agree on.
    let result: serde_json::Value =
        serde_json::from_str(&activity.result_json).expect("the result is JSON");
    assert_eq!(
        result,
        serde_json::json!({"exitCode": 0, "output": "src"}),
        "the string tool_output must arrive parsed"
    );
}

// ---------------------------------------------------------------------------
// Reaching a daemon embedded in an application
//
// Tddy Desktop's daemon serves no HTTP RPC: `--daemon` there names the GitHub sign-in callback,
// which answers every report with an empty 404 the fail-quiet contract swallows. Its agent-tool
// socket — `tddy-rpc` length-prefixed framing over a Unix stream, the full RPC roster behind it —
// is the channel a co-located process has, and `--daemon-socket` names it.
// ---------------------------------------------------------------------------

/// A daemon's agent-tool socket serving **only** `activity.ActivityService`, one endpoint per
/// connection exactly as `tddy_daemon_kernel::agent_tool_sockets` serves its roster. Dropping it stops
/// accepting connections and removes the socket.
struct AnAgentToolSocket {
    path: std::path::PathBuf,
    calls: Arc<Mutex<Vec<RecordedCall>>>,
    serving: tokio::task::JoinHandle<()>,
}

impl AnAgentToolSocket {
    fn bind(tag: &str) -> Self {
        let calls: Arc<Mutex<Vec<RecordedCall>>> = Arc::new(Mutex::new(Vec::new()));
        let path = short_ipc_socket_path_on(&tddy_fs::DiskFs, tag);
        let _ = std::fs::remove_file(&path);
        let listener = tokio::net::UnixListener::bind(&path).expect("bind the agent-tool socket");
        let served_calls = Arc::clone(&calls);
        let serving = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let calls = Arc::clone(&served_calls);
                tokio::spawn(async move {
                    let (read_half, write_half) = tokio::io::split(stream);
                    let (_client, endpoint) = tddy_stdio::StdioEndpoint::from_duplex(
                        read_half,
                        write_half,
                        MultiRpcService::new(vec![ServiceEntry {
                            name: tddy_service::session_activity::ACTIVITY_SERVICE,
                            service: Arc::new(RecordingActivityService { calls })
                                as Arc<dyn RpcService>,
                        }]),
                        tddy_rpc::RequestTransport::UnixSocket,
                    );
                    endpoint.run().await;
                });
            }
        });
        Self {
            path,
            calls,
            serving,
        }
    }

    fn body_of(&self, method: &str) -> Option<Vec<u8>> {
        recorded_body(&self.calls, method)
    }

    fn methods(&self) -> Vec<String> {
        recorded_methods(&self.calls)
    }
}

impl Drop for AnAgentToolSocket {
    fn drop(&mut self) {
        self.serving.abort();
        let _ = std::fs::remove_file(&self.path);
    }
}

/// Where Tddy Desktop's `listen.web_port` points a hook: a port answering no RPC. Unroutable here,
/// so a report that went to it instead of the socket is lost, as it was on the desktop.
const NO_HTTP_RPC: &str = "http://127.0.0.1:1";

/// On an embedded daemon a `PostToolUse` hook given the agent-tool socket delivers **both** reports
/// over it — the status that moves the session and the tool row its Activity pane is built from.
#[tokio::test]
async fn a_hook_given_the_agent_tool_socket_delivers_both_reports_over_it() {
    // Given an embedded daemon's agent-tool socket, and an HTTP address that answers no RPC
    let socket = AnAgentToolSocket::bind("hooksocket");

    // When a PostToolUse hook fires, told of both
    run_session_hook_reaching(
        vec![
            "--daemon".into(),
            NO_HTTP_RPC.into(),
            "--daemon-socket".into(),
            socket.path.to_string_lossy().into_owned(),
        ],
        "embedded-session-1",
        r#"{"hook_event_name":"PostToolUse","session_id":"embedded-session-1","tool_name":"Bash","tool_input":{"command":"cargo build"},"tool_response":{"stdout":"done"}}"#,
    )
    .await;

    // Then the status report arrived over the socket, naming the session it was run for
    let status_body = socket.body_of("ReportSessionStatus").unwrap_or_else(|| {
        panic!(
            "ReportSessionStatus never reached the agent-tool socket; it was asked for {:?}",
            socket.methods()
        )
    });
    let status = ReportSessionStatusRequest::decode(&status_body[..])
        .expect("decode the ReportSessionStatusRequest the hook sent");
    assert_eq!(status.session_id, "embedded-session-1");
    assert_eq!(status.hook_token, "tok-coordinate");
    assert_eq!(status.status, "ExecutingTool");

    // …and so did the agent-activity report, carrying the tool the hook fired for
    let activity_body = socket.body_of("ReportAgentActivity").unwrap_or_else(|| {
        panic!(
            "ReportAgentActivity never reached the agent-tool socket; it was asked for {:?}",
            socket.methods()
        )
    });
    let activity = ReportAgentActivityRequest::decode(&activity_body[..])
        .expect("decode the ReportAgentActivityRequest the hook sent");
    assert_eq!(activity.session_id, "embedded-session-1");
    assert_eq!(activity.hook_token, "tok-coordinate");
    assert_eq!(activity.tool_name, "Bash");
}

/// A hook must finish promptly even when its socket is dead, or Claude Code waits on it.
const A_PROMPT_HOOK: std::time::Duration = std::time::Duration::from_secs(5);

/// The socket file an exited embedded daemon leaves behind: bound once, nobody listening since.
/// Dropping it removes the file.
struct ADeadAgentToolSocket {
    path: std::path::PathBuf,
}

impl ADeadAgentToolSocket {
    fn left_behind(tag: &str) -> Self {
        let path = short_ipc_socket_path_on(&tddy_fs::DiskFs, tag);
        let _ = std::fs::remove_file(&path);
        drop(std::os::unix::net::UnixListener::bind(&path).expect("bind the agent-tool socket"));
        Self { path }
    }
}

impl Drop for ADeadAgentToolSocket {
    fn drop(&mut self) {
        let _ = std::fs::remove_file(&self.path);
    }
}

/// The fail-quiet contract over the socket transport: a hook pointed at an agent-tool socket
/// nobody listens on — the file an exited Tddy Desktop left behind — still exits 0, and promptly.
#[tokio::test]
async fn a_hook_given_a_dead_agent_tool_socket_still_exits_zero_promptly() {
    // Given an agent-tool socket file nobody listens on, and an HTTP address that answers no RPC
    let socket = ADeadAgentToolSocket::left_behind("deadsocket");

    // When a PostToolUse hook fires, told of both
    let started = std::time::Instant::now();
    run_session_hook_reaching(
        vec![
            "--daemon".into(),
            NO_HTTP_RPC.into(),
            "--daemon-socket".into(),
            socket.path.to_string_lossy().into_owned(),
        ],
        "embedded-session-dead",
        r#"{"hook_event_name":"PostToolUse","session_id":"embedded-session-dead","tool_name":"Bash","tool_input":{"command":"ls"},"tool_response":{"stdout":""}}"#,
    )
    .await;

    // Then it exited 0 (asserted by the runner) without keeping Claude Code waiting
    let took = started.elapsed();
    assert!(
        took < A_PROMPT_HOOK,
        "a hook on a dead socket must return within {A_PROMPT_HOOK:?}; took {took:?}"
    );
}

// ---------------------------------------------------------------------------
// What the agent asks (`#home-inbox` 3/8)
//
// `PermissionRequest` and `PreToolUse` of `AskUserQuestion` are hooks Claude waits on, and their
// stdout is Claude's contract: a hook that prints a decision answers the prompt for the person. So
// these run the real binary and assert on exactly the exit code and the stdout, and on what the
// daemon was sent.
// ---------------------------------------------------------------------------

/// Run `session-hook` against `daemon`, feeding it `stdin_json`, and return what it printed on
/// stdout. Blocking, so it runs off the reactor: the endpoint under test is served by this same
/// runtime.
async fn stdout_of_session_hook_against(daemon: &str, session: &str, stdin_json: &str) -> Vec<u8> {
    stdout_of_session_hook_with(&[], daemon, session, stdin_json).await
}

/// Run the **waiting** `session-hook` (`--await-answer`) against `daemon`, as the settings install
/// it for `AskUserQuestion`, and return what it printed on stdout. Since the catch-all `PreToolUse`
/// group (`#target-parity` 4/7), a `PreToolUse` without `--await-answer` reports activity only, so
/// the status report a question raises comes from this one.
async fn stdout_of_waiting_session_hook_against(
    daemon: &str,
    session: &str,
    stdin_json: &str,
) -> Vec<u8> {
    stdout_of_session_hook_with(&["--await-answer"], daemon, session, stdin_json).await
}

async fn stdout_of_session_hook_with(
    extra_args: &[&str],
    daemon: &str,
    session: &str,
    stdin_json: &str,
) -> Vec<u8> {
    let extra_args: Vec<String> = extra_args.iter().map(|a| a.to_string()).collect();
    let daemon = daemon.to_string();
    let session = session.to_string();
    let stdin_json = stdin_json.to_string();
    tokio::task::spawn_blocking(move || {
        tddy_tools_bin()
            .args(["session-hook", "--session", &session, "--daemon", &daemon])
            .args(["--os-user", "testuser", "--hook-token", "tok-coordinate"])
            .args(&extra_args)
            .write_stdin(stdin_json)
            .assert()
            .success()
            .get_output()
            .stdout
            .clone()
    })
    .await
    .expect("the session-hook subprocess ran to completion")
}

/// The `ReportSessionStatus` request `endpoint` was sent.
fn the_status_report_sent_to(endpoint: &AnActivityEndpoint) -> ReportSessionStatusRequest {
    let body = endpoint.body_of("ReportSessionStatus").unwrap_or_else(|| {
        panic!(
            "ReportSessionStatus never reached the endpoint; it was asked for {:?}",
            endpoint.methods()
        )
    });
    ReportSessionStatusRequest::decode(&body[..]).expect("decode the ReportSessionStatusRequest")
}

#[tokio::test]
async fn the_permission_request_hook_sends_the_tool_and_input_and_exits_zero_with_empty_stdout() {
    // Given a daemon serving the activity service
    let endpoint = AnActivityEndpoint::start().await;

    // When Claude's PermissionRequest hook fires for `cargo publish`
    let stdout = stdout_of_session_hook_against(
        &endpoint.base_url,
        "question-session-1",
        r#"{"hook_event_name":"PermissionRequest","session_id":"question-session-1","tool_name":"Bash","tool_input":{"command":"cargo publish"}}"#,
    )
    .await;

    // Then it printed nothing, so Claude's own prompt still appears (and it exited 0: asserted by
    // the runner)
    assert_eq!(String::from_utf8_lossy(&stdout), "");
    // And the daemon was told what is asked
    let report = the_status_report_sent_to(&endpoint);
    assert_eq!(report.session_id, "question-session-1");
    assert_eq!(report.status, "WaitingForInput");
    assert_eq!(report.hook_event_name, "PermissionRequest");
    assert_eq!(report.tool_name, "Bash");
    assert_eq!(report.tool_input_json, r#"{"command":"cargo publish"}"#);
}

#[tokio::test]
async fn the_ask_user_question_hook_sends_the_tool_and_input_and_exits_zero_with_empty_stdout() {
    // Given a daemon serving the activity service
    let endpoint = AnActivityEndpoint::start().await;

    // When Claude's waiting PreToolUse hook fires for AskUserQuestion, and no orchestrator answers
    let stdout = stdout_of_waiting_session_hook_against(
        &endpoint.base_url,
        "question-session-2",
        r#"{"hook_event_name":"PreToolUse","session_id":"question-session-2","tool_name":"AskUserQuestion","tool_input":{"questions":[{"question":"Which language?","header":"Language","multiSelect":false,"options":[{"label":"Rust","description":"fast"}]}]}}"#,
    )
    .await;

    // Then it printed nothing, so Claude asks its question as it always did
    assert_eq!(String::from_utf8_lossy(&stdout), "");
    // And the daemon was told what is asked
    let report = the_status_report_sent_to(&endpoint);
    assert_eq!(report.status, "WaitingForInput");
    assert_eq!(report.hook_event_name, "PreToolUse");
    assert_eq!(report.tool_name, "AskUserQuestion");
    let input: serde_json::Value =
        serde_json::from_str(&report.tool_input_json).expect("the input is JSON");
    assert_eq!(
        input["questions"][0]["question"],
        serde_json::json!("Which language?")
    );
}

#[tokio::test]
async fn session_hook_protocol_antigravity_outputs_valid_protojson() {
    // Given a daemon serving the activity service
    let endpoint = AnActivityEndpoint::start().await;

    // When session-hook runs with `--protocol antigravity` for lifecycle and tool events
    let pre_stdout = stdout_of_session_hook_with(
        &["--protocol", "antigravity", "--event", "PreToolUse"],
        &endpoint.base_url,
        "agy-session-1",
        r#"{"hookEventName":"PreToolUse","conversationId":"conv-42","toolCall":{"id":"call-1","name":"read_file","args":{"Path":"/tmp/a.rs"}}}"#,
    )
    .await;
    let post_stdout = stdout_of_session_hook_with(
        &["--protocol", "antigravity", "--event", "PostToolUse"],
        &endpoint.base_url,
        "agy-session-1",
        r#"{"hookEventName":"PostToolUse","conversationId":"conv-42","toolCall":{"id":"call-1","name":"read_file","args":{"Path":"/tmp/a.rs"}},"result":{"content":"ok"}}"#,
    )
    .await;
    let start_stdout = stdout_of_session_hook_with(
        &["--protocol", "antigravity", "--event", "SessionStart"],
        &endpoint.base_url,
        "agy-session-1",
        r#"{"hookEventName":"SessionStart","conversationId":"conv-42","modelName":"gemini-3-pro"}"#,
    )
    .await;
    let stop_stdout = stdout_of_session_hook_with(
        &["--protocol", "antigravity", "--event", "Stop"],
        &endpoint.base_url,
        "agy-session-1",
        r#"{"hookEventName":"Stop","conversationId":"conv-42"}"#,
    )
    .await;

    // Then PreToolUse returns protojson `{"decision":"allow"}` and the other hooks return `{}`
    let pre_json: serde_json::Value = serde_json::from_slice(&pre_stdout).unwrap_or_else(|err| {
        panic!(
            "PreToolUse stdout was not valid JSON ({err}): {:?}",
            String::from_utf8_lossy(&pre_stdout)
        )
    });
    let post_json: serde_json::Value = serde_json::from_slice(&post_stdout).unwrap_or_else(|err| {
        panic!(
            "PostToolUse stdout was not valid JSON ({err}): {:?}",
            String::from_utf8_lossy(&post_stdout)
        )
    });
    let start_json: serde_json::Value =
        serde_json::from_slice(&start_stdout).unwrap_or_else(|err| {
            panic!(
                "SessionStart stdout was not valid JSON ({err}): {:?}",
                String::from_utf8_lossy(&start_stdout)
            )
        });
    let stop_json: serde_json::Value = serde_json::from_slice(&stop_stdout).unwrap_or_else(|err| {
        panic!(
            "Stop stdout was not valid JSON ({err}): {:?}",
            String::from_utf8_lossy(&stop_stdout)
        )
    });

    assert_eq!(pre_json, serde_json::json!({"decision": "allow"}));
    assert_eq!(post_json, serde_json::json!({}));
    assert_eq!(start_json, serde_json::json!({}));
    assert_eq!(stop_json, serde_json::json!({}));
}

#[tokio::test]
async fn session_hook_protocol_antigravity_malformed_payload_exits_zero_with_protojson() {
    // Given an unreachable daemon URL and malformed stdin payloads
    let unroutable = "http://127.0.0.1:1";

    // When session-hook runs with `--protocol antigravity` for PreToolUse and SessionStart
    let pre_stdout = stdout_of_session_hook_with(
        &["--protocol", "antigravity", "--event", "PreToolUse"],
        unroutable,
        "agy-malformed-1",
        "{broken",
    )
    .await;
    let start_stdout = stdout_of_session_hook_with(
        &["--protocol", "antigravity", "--event", "SessionStart"],
        unroutable,
        "agy-malformed-1",
        "{broken",
    )
    .await;

    // Then both still exit 0 and emit valid protojson
    let pre_json: serde_json::Value =
        serde_json::from_slice(&pre_stdout).expect("PreToolUse stdout is valid JSON");
    let start_json: serde_json::Value =
        serde_json::from_slice(&start_stdout).expect("SessionStart stdout is valid JSON");
    assert_eq!(pre_json, serde_json::json!({"decision": "allow"}));
    assert_eq!(start_json, serde_json::json!({}));
}

#[tokio::test]
async fn session_hook_antigravity_orchestrator_guard_denies_native_tools_and_allows_tddy_tools() {
    // Given
    let endpoint = AnActivityEndpoint::start().await;
    let guard_args = [
        "--protocol",
        "antigravity",
        "--orchestrator-guard",
        "--mcp-cache-dir",
        "/home/ada/.gemini/antigravity-cli/mcp/tddy-tools",
        "--event",
        "PreToolUse",
    ];

    // When PreToolUse fires for a workspace read, an MCP schema-cache read, and `tddy-tools` MCP
    let denied_stdout = stdout_of_session_hook_with(
        &guard_args,
        &endpoint.base_url,
        "agy-orch-1",
        r#"{"hookEventName":"PreToolUse","conversationId":"conv-orch","toolCall":{"id":"c1","name":"read_file","args":{"Path":"/repo/src/lib.rs"}}}"#,
    )
    .await;
    let cache_stdout = stdout_of_session_hook_with(
        &guard_args,
        &endpoint.base_url,
        "agy-orch-1",
        r#"{"hookEventName":"PreToolUse","conversationId":"conv-orch","toolCall":{"id":"c2","name":"read_file","args":{"Path":"/home/ada/.gemini/antigravity-cli/mcp/tddy-tools/ListSessions.json"}}}"#,
    )
    .await;
    let mcp_stdout = stdout_of_session_hook_with(
        &guard_args,
        &endpoint.base_url,
        "agy-orch-1",
        r#"{"hookEventName":"PreToolUse","conversationId":"conv-orch","toolCall":{"id":"c3","name":"call_mcp_tool","args":{"ServerName":"tddy-tools","ToolName":"ListSessions","Arguments":{}}}}"#,
    )
    .await;

    // Then the workspace read receives a `deny` decision with reason, while cache + tddy-tools return `allow`
    let denied_json: serde_json::Value =
        serde_json::from_slice(&denied_stdout).expect("denied stdout is valid JSON");
    assert_eq!(denied_json["decision"], serde_json::json!("deny"));
    assert!(
        denied_json["reason"]
            .as_str()
            .is_some_and(|r| !r.is_empty()),
        "expected non-empty deny reason in {denied_json}"
    );
    let cache_json: serde_json::Value =
        serde_json::from_slice(&cache_stdout).expect("cache stdout is valid JSON");
    let mcp_json: serde_json::Value =
        serde_json::from_slice(&mcp_stdout).expect("mcp stdout is valid JSON");
    assert_eq!(cache_json, serde_json::json!({"decision": "allow"}));
    assert_eq!(mcp_json, serde_json::json!({"decision": "allow"}));
}
