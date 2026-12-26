//! Acceptance test for `--stdio` on `tddy-coder`: the remote-control surface (`tddy.v1.TddyRemote`)
//! served over the process's own stdin/stdout via `tddy-stdio`, in addition to `--grpc`'s
//! `tonic::transport::Server` — the two transports run concurrently, not exclusively.
//!
//! See docs/ft/coder/1-WIP/PRD-2026-07-01-stdio-transport-for-grpc-binaries.md (Milestone 2).

use std::time::Duration;

use async_trait::async_trait;
use prost::Message;
use tddy_rpc::{RpcMessage, RpcResult, RpcService, Status};
use tddy_service::gen::{
    client_message, server_message, ClientMessage, ServerMessage, SubmitFeatureInput,
};
use tddy_stdio::spawn_child_endpoint;
use tokio::process::Command;
use tokio::time::timeout;
use tokio_stream::wrappers::ReceiverStream;
use tonic::Request;

/// Bounded safety net around calls otherwise driven entirely by async channels (see fluent-tests
/// "Testing Async Code"). Generous enough to absorb `tddy-coder` process startup under CI load,
/// but still well under the 10s E2E ceiling.
const CALL_TIMEOUT: Duration = Duration::from_secs(8);

/// `tddy-coder --stdio` never calls back into the test process for this scenario — any inbound
/// request here would be a bug, so it fails loudly rather than silently no-op'ing.
struct NoCallbackService;

#[async_trait]
impl RpcService for NoCallbackService {
    async fn handle_rpc(&self, service: &str, method: &str, _message: &RpcMessage) -> RpcResult {
        RpcResult::Unary(Err(Status::unimplemented(format!(
            "test process hosts no callback service, got {service}/{method}"
        ))))
    }
}

/// Path to the `tddy-coder` binary. `CARGO_BIN_EXE_tddy-coder` is only set by Cargo for binaries
/// of the *current* package; `tddy-e2e` doesn't declare a `tddy-coder` bin target itself, so this
/// falls back to deriving the path from the test binary's own location (mirrors
/// `terminal_service_livekit.rs`'s existing fallback for the same reason).
fn tddy_coder_exe_path() -> String {
    std::env::var("CARGO_BIN_EXE_tddy-coder").unwrap_or_else(|_| {
        let exe = std::env::current_exe().expect("current exe");
        let deps = exe.parent().expect("exe parent");
        let debug = deps.parent().expect("deps parent");
        debug.join("tddy-coder").display().to_string()
    })
}

fn tddy_coder_stdio_command(tddy_data_dir: &std::path::Path) -> Command {
    let mut command = Command::new(tddy_coder_exe_path());
    command.env_clear().args([
        "--agent",
        "stub",
        "--stdio",
        "--tddy-data-dir",
        tddy_data_dir.to_str().expect("utf8 tmp path"),
    ]);
    command
}

/// `tddy-coder --stdio --grpc 0`: the kernel picks the gRPC port when the child binds it, so no
/// other process can take it between a probe and the bind (the probe-then-release port this test
/// used to pass went to a parallel test under load, and the connect reached that test's listener).
/// `--session-dir` puts the child's log, where it announces the bound address, at a path the test
/// knows.
fn tddy_coder_stdio_and_grpc_command(
    tddy_data_dir: &std::path::Path,
    session_dir: &std::path::Path,
) -> Command {
    let mut command = Command::new(tddy_coder_exe_path());
    command.env_clear().args([
        "--agent",
        "stub",
        "--stdio",
        "--grpc",
        "0",
        "--tddy-data-dir",
        tddy_data_dir.to_str().expect("utf8 tmp path"),
        "--session-dir",
        session_dir.to_str().expect("utf8 tmp path"),
    ]);
    command
}

/// The port the child announces once its gRPC listener is bound (`gRPC server listening on
/// <addr>` in `<session_dir>/logs/debug.log`): a readiness signal, so the connect that
/// follows needs no retry.
async fn announced_grpc_port(session_dir: &std::path::Path) -> u16 {
    const ANNOUNCEMENT: &str = "gRPC server listening on ";
    let log = session_dir.join("logs").join("debug.log");
    timeout(CALL_TIMEOUT, async {
        loop {
            let contents = tokio::fs::read_to_string(&log).await.unwrap_or_default();
            if let Some(port) = contents.lines().find_map(|line| {
                let addr = line.split(ANNOUNCEMENT).nth(1)?.trim();
                addr.parse::<std::net::SocketAddr>().ok().map(|a| a.port())
            }) {
                return port;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await
    .unwrap_or_else(|_| panic!("no `{ANNOUNCEMENT}` line in {}", log.display()))
}

#[tokio::test]
async fn submits_a_feature_input_over_stdio_and_receives_a_goal_started_event() {
    // Given `tddy-coder --stdio` spawned as a child, driven entirely over its stdin/stdout
    let tddy_data_dir =
        std::env::temp_dir().join(format!("tddy-stdio-e2e-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tddy_data_dir).expect("create tddy data dir");
    let endpoint =
        spawn_child_endpoint(tddy_coder_stdio_command(&tddy_data_dir), NoCallbackService)
            .await
            .expect("spawn tddy-coder --stdio");
    let (mut sender, mut responses) = endpoint
        .client
        .start_bidi_stream("tddy.v1.TddyRemote", "Stream")
        .expect("start TddyRemote.Stream bidi call");

    // When submitting a feature input as the first message on the stream
    let submit = ClientMessage {
        intent: Some(client_message::Intent::SubmitFeatureInput(
            SubmitFeatureInput {
                text: "Build auth".to_string(),
            },
        )),
    };
    sender
        .send(submit.encode_to_vec(), false)
        .await
        .expect("send SubmitFeatureInput frame");

    // Then a decodable ServerMessage carrying GoalStarted arrives — proving the bytes on the wire
    // are clean RPC frames the peer's FrameDecoder can parse, not corrupted by stray stdout writes
    // from logging, TUI rendering, or a plain-mode fallback running concurrently with --stdio
    let mut seen_goal_started = false;
    for _ in 0..50 {
        let next = timeout(CALL_TIMEOUT, responses.recv())
            .await
            .expect("ServerMessage frame timed out");
        let Some(frame) = next else {
            break;
        };
        let bytes = frame.expect("stream item error");
        let message = ServerMessage::decode(bytes.as_slice()).expect("decode ServerMessage");
        if matches!(message.event, Some(server_message::Event::GoalStarted(_))) {
            seen_goal_started = true;
            break;
        }
    }

    assert!(
        seen_goal_started,
        "expected a GoalStarted event over the stdio RPC channel"
    );
}

#[tokio::test]
async fn serves_grpc_and_stdio_concurrently_from_the_same_process() {
    // Given `tddy-coder --stdio --grpc <port>` spawned as a child — both transports requested at
    // once, driven by the same underlying Presenter
    let tddy_data_dir =
        std::env::temp_dir().join(format!("tddy-stdio-grpc-e2e-{}", uuid::Uuid::new_v4()));
    std::fs::create_dir_all(&tddy_data_dir).expect("create tddy data dir");
    let session_dir = tddy_data_dir.join("session");
    let endpoint = spawn_child_endpoint(
        tddy_coder_stdio_and_grpc_command(&tddy_data_dir, &session_dir),
        NoCallbackService,
    )
    .await
    .expect("spawn tddy-coder --stdio --grpc");

    // Connect and subscribe both channels *before* submitting, so both observe the same
    // broadcast GoalStarted event rather than racing a late subscriber against it.
    let (mut stdio_sender, mut stdio_responses) = endpoint
        .client
        .start_bidi_stream("tddy.v1.TddyRemote", "Stream")
        .expect("start TddyRemote.Stream bidi call over stdio");

    // The gRPC listener binds on its own background thread inside the child: wait for it to say
    // which port it bound.
    let grpc_port = announced_grpc_port(&session_dir).await;
    let mut grpc_client = timeout(
        CALL_TIMEOUT,
        tddy_service::gen::tddy_remote_client::TddyRemoteClient::connect(format!(
            "http://127.0.0.1:{grpc_port}"
        )),
    )
    .await
    .expect("gRPC connect timed out")
    .expect("connect to the announced gRPC port");
    let (_grpc_tx, grpc_rx) = tokio::sync::mpsc::channel(4);
    let mut grpc_stream = grpc_client
        .stream(Request::new(ReceiverStream::new(grpc_rx)))
        .await
        .expect("start TddyRemote.Stream over gRPC")
        .into_inner();

    // When submitting a feature input over the stdio channel only
    let submit = ClientMessage {
        intent: Some(client_message::Intent::SubmitFeatureInput(
            SubmitFeatureInput {
                text: "Build auth".to_string(),
            },
        )),
    };
    stdio_sender
        .send(submit.encode_to_vec(), false)
        .await
        .expect("send SubmitFeatureInput frame over stdio");

    // Then both the stdio channel...
    let mut seen_on_stdio = false;
    for _ in 0..50 {
        let Some(frame) = timeout(CALL_TIMEOUT, stdio_responses.recv())
            .await
            .expect("ServerMessage frame timed out on stdio")
        else {
            break;
        };
        let bytes = frame.expect("stream item error on stdio");
        let message = ServerMessage::decode(bytes.as_slice()).expect("decode ServerMessage");
        if matches!(message.event, Some(server_message::Event::GoalStarted(_))) {
            seen_on_stdio = true;
            break;
        }
    }
    assert!(seen_on_stdio, "expected GoalStarted over the stdio channel");

    // ...and independently the already-connected gRPC channel observe the same GoalStarted event
    // — proving the two transports are live and driven by the same presenter at the same time,
    // not mutually exclusive
    let mut seen_on_grpc = false;
    for _ in 0..50 {
        match timeout(CALL_TIMEOUT, grpc_stream.message()).await {
            Ok(Ok(Some(msg))) => {
                if matches!(msg.event, Some(server_message::Event::GoalStarted(_))) {
                    seen_on_grpc = true;
                    break;
                }
            }
            Ok(Ok(None)) => break,
            _ => break,
        }
    }
    assert!(seen_on_grpc, "expected GoalStarted over the gRPC channel");
}
