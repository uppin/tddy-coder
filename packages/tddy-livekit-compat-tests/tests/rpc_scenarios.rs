//! Integration tests for RPC scenarios over LiveKit data channel.
//!
//! One test per scenario; each starts its own LiveKit server handle (`LiveKitTestkit`), so the
//! container, when one is started, is cleaned up via `Drop` when the test ends, and each builds its
//! room with `LiveKitTestkit::unique_room`.
//! Includes **loopback tunnel** (`LoopbackTunnelService.StreamBytes` → session-host TCP).
//!
//! Run with: `scripts/bazel-livekit.sh //packages/tddy-livekit-compat-tests:all`; this suite is
//! `nonhermetic-test-rpc_scenarios`
//! Debug:    with a LiveKit server in `LIVEKIT_TESTKIT_WS_URL`:
//!           scripts/bazel-run.sh test --config=livekit --test_env=RUST_LOG=debug
//!           //packages/tddy-livekit-compat-tests:nonhermetic-test-rpc_scenarios
//!           --test_arg=--nocapture

use anyhow::Result;
use async_trait::async_trait;
use futures_util::StreamExt;
use livekit::prelude::*;
use prost::Message;
use serial_test::serial;
use std::sync::atomic::{AtomicBool, AtomicUsize, Ordering};
use std::sync::Arc;
use std::time::Duration;
use tddy_livekit::client::RpcClient;
use tddy_livekit::participant::LiveKitParticipant;
use tddy_livekit::token::TokenGenerator;
use tddy_livekit::token::DEFAULT_LIVEKIT_JWT_TTL_SECS;
use tddy_livekit_testkit::LiveKitTestkit;
use tddy_rpc::Code;
use tddy_service::proto::loopback_tunnel::TunnelChunk;
use tddy_service::proto::test::{EchoRequest, EchoResponse, EchoService};
use tddy_service::{
    EchoServiceImpl, EchoServiceServer, LoopbackTunnelServiceImpl, LoopbackTunnelServiceServer,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::TcpListener;
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;

const RPC_TOPIC: &str = "tddy-rpc";

const SERVER_IDENTITY: &str = "server";
const CLIENT_IDENTITY: &str = "client";
const CLIENT1_IDENTITY: &str = "client1";
const CLIENT2_IDENTITY: &str = "client2";
const PARTICIPANT_TIMEOUT: Duration = Duration::from_secs(10);

async fn wait_for_participant(
    room: &Room,
    events: &mut tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    identity: &str,
) -> Result<()> {
    let target: ParticipantIdentity = identity.to_string().into();
    if room.remote_participants().contains_key(&target) {
        log::info!(
            "[rpc_scenarios] wait_for_participant: {} already present",
            identity
        );
        return Ok(());
    }
    log::info!(
        "[rpc_scenarios] wait_for_participant: waiting for {} (remote_participants={})",
        identity,
        room.remote_participants().len()
    );
    tokio::time::timeout(PARTICIPANT_TIMEOUT, async {
        while let Some(event) = events.recv().await {
            if let RoomEvent::ParticipantConnected(p) = event {
                log::debug!(
                    "wait_for_participant: ParticipantConnected {:?}",
                    p.identity()
                );
                if p.identity() == target {
                    log::info!(
                        "[rpc_scenarios] wait_for_participant: ParticipantConnected {:?}",
                        p.identity()
                    );
                    return;
                }
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("Timed out waiting for participant '{}'", identity))?;
    Ok(())
}

/// Bidi echo service that counts handler invocations and includes sequence numbers.
/// If multiple handlers are created for a single bidi session (the bug), each
/// handler reports seq=1 with an independent handler_id. A correctly-managed
/// session produces sequential `seq` values from a single handler.
struct CountingEchoService {
    bidi_handler_count: Arc<AtomicUsize>,
}

#[async_trait]
impl EchoService for CountingEchoService {
    type EchoServerStreamStream = ReceiverStream<Result<EchoResponse, tddy_rpc::Status>>;
    type EchoBidiStreamStream = ReceiverStream<Result<EchoResponse, tddy_rpc::Status>>;

    async fn echo(
        &self,
        request: tddy_rpc::Request<EchoRequest>,
    ) -> Result<tddy_rpc::Response<EchoResponse>, tddy_rpc::Status> {
        Ok(tddy_rpc::Response::new(EchoResponse {
            message: request.into_inner().message,
            timestamp: 0,
        }))
    }

    async fn echo_server_stream(
        &self,
        _request: tddy_rpc::Request<EchoRequest>,
    ) -> Result<tddy_rpc::Response<Self::EchoServerStreamStream>, tddy_rpc::Status> {
        Err(tddy_rpc::Status::unimplemented("not used"))
    }

    async fn echo_client_stream(
        &self,
        _request: tddy_rpc::Request<tddy_rpc::Streaming<EchoRequest>>,
    ) -> Result<tddy_rpc::Response<EchoResponse>, tddy_rpc::Status> {
        Err(tddy_rpc::Status::unimplemented("not used"))
    }

    async fn echo_bidi_stream(
        &self,
        request: tddy_rpc::Request<tddy_rpc::Streaming<EchoRequest>>,
    ) -> Result<tddy_rpc::Response<Self::EchoBidiStreamStream>, tddy_rpc::Status> {
        let handler_id = self.bidi_handler_count.fetch_add(1, Ordering::SeqCst) + 1;
        let stream = request.into_inner();
        let (tx, rx) = mpsc::channel(16);
        tokio::spawn(async move {
            futures_util::pin_mut!(stream);
            let mut seq = 0u32;
            while let Some(item) = stream.next().await {
                match item {
                    Ok(req) => {
                        seq += 1;
                        let _ = tx
                            .send(Ok(EchoResponse {
                                message: format!(
                                    "handler={} seq={} msg={}",
                                    handler_id, seq, req.message
                                ),
                                timestamp: 0,
                            }))
                            .await;
                    }
                    Err(e) => {
                        let _ = tx.send(Err(e)).await;
                    }
                }
            }
        });
        Ok(tddy_rpc::Response::new(ReceiverStream::new(rx)))
    }
}

struct CountingHarness {
    rpc_client: RpcClient,
    handler_count: Arc<AtomicUsize>,
    server_handle: tokio::task::JoinHandle<()>,
}

impl CountingHarness {
    async fn start(livekit: &LiveKitTestkit, room_name: &str) -> Result<Self> {
        let url = livekit.get_ws_url();
        let handler_count = Arc::new(AtomicUsize::new(0));

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        let service = CountingEchoService {
            bidi_handler_count: handler_count.clone(),
        };
        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            EchoServiceServer::new(service),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;

        let rpc_events = client_room.subscribe();
        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;

        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        Ok(Self {
            rpc_client,
            handler_count,
            server_handle,
        })
    }

    fn teardown(self) {
        self.server_handle.abort();
    }
}

struct TestHarness {
    rpc_client: RpcClient,
    server_handle: tokio::task::JoinHandle<()>,
}

impl TestHarness {
    async fn start(livekit: &LiveKitTestkit, room_name: &str) -> Result<Self> {
        let url = livekit.get_ws_url();
        log::debug!("TestHarness::start room={} url={}", room_name, url);

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        log::debug!("TestHarness: connecting server participant");
        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            EchoServiceServer::new(EchoServiceImpl),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        log::debug!("TestHarness: connecting client participant");
        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;

        let rpc_events = client_room.subscribe();
        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;
        log::info!(
            "[rpc_scenarios] TestHarness: harness ready for room={}",
            room_name
        );

        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        Ok(Self {
            rpc_client,
            server_handle,
        })
    }

    fn teardown(self) {
        log::debug!("TestHarness::teardown aborting server task");
        self.server_handle.abort();
    }
}

/// `LoopbackTunnelService` dials `127.0.0.1:{port}` on the host running the server participant.
struct LoopbackTunnelHarness {
    rpc_client: RpcClient,
    server_handle: tokio::task::JoinHandle<()>,
    echo_task: tokio::task::JoinHandle<()>,
    loopback_port: u16,
}

impl LoopbackTunnelHarness {
    async fn start(livekit: &LiveKitTestkit, room_name: &str) -> Result<Self> {
        let url = livekit.get_ws_url();

        let listener = TcpListener::bind("127.0.0.1:0").await?;
        let loopback_port = listener.local_addr()?.port();
        anyhow::ensure!(
            loopback_port >= 1024,
            "loopback tunnel test expects non-privileged ephemeral port"
        );

        let echo_task = tokio::spawn(async move {
            let Ok((mut stream, _)) = listener.accept().await else {
                return;
            };
            let mut buf = [0u8; 64];
            let Ok(n) = stream.read(&mut buf).await else {
                return;
            };
            if n > 0 && &buf[..n] == b"ping" {
                let _ = stream.write_all(b"pong").await;
            }
        });

        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;

        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            LoopbackTunnelServiceServer::new(LoopbackTunnelServiceImpl),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client_room, mut client_events) =
            Room::connect(&url, &client_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("loopback tunnel client connect: {}", e))?;

        wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;

        let rpc_events = client_room.subscribe();
        let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);

        Ok(Self {
            rpc_client,
            server_handle,
            echo_task,
            loopback_port,
        })
    }

    fn teardown(self) {
        self.server_handle.abort();
        self.echo_task.abort();
    }
}

/// Harness with server + 2 clients. Client2 counts RPC DataReceived to verify it does not receive responses meant for client1.
struct ThreeParticipantHarness {
    client1_rpc: RpcClient,
    client2_rpc_received: Arc<AtomicUsize>,
    server_handle: tokio::task::JoinHandle<()>,
    _client2_listener: tokio::task::JoinHandle<()>,
}

impl ThreeParticipantHarness {
    async fn start(livekit: &LiveKitTestkit, room_name: &str) -> Result<Self> {
        let url = livekit.get_ws_url();
        let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
        let client1_token = livekit.generate_token(room_name, CLIENT1_IDENTITY)?;
        let client2_token = livekit.generate_token(room_name, CLIENT2_IDENTITY)?;

        let server = LiveKitParticipant::connect(
            &url,
            &server_token,
            EchoServiceServer::new(EchoServiceImpl),
            RoomOptions::default(),
            None,
            None,
        )
        .await?;
        let server_handle = tokio::spawn(async move { server.run().await });

        let (client1_room, mut client1_events) =
            Room::connect(&url, &client1_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client1 connect: {}", e))?;
        wait_for_participant(&client1_room, &mut client1_events, SERVER_IDENTITY).await?;
        let client1_rpc_events = client1_room.subscribe();
        let client1_rpc = RpcClient::new(
            client1_room,
            SERVER_IDENTITY.to_string(),
            client1_rpc_events,
        );

        let (client2_room, mut client2_events) =
            Room::connect(&url, &client2_token, RoomOptions::default())
                .await
                .map_err(|e| anyhow::anyhow!("client2 connect: {}", e))?;
        wait_for_participant(&client2_room, &mut client2_events, SERVER_IDENTITY).await?;
        let mut client2_rpc_events = client2_room.subscribe();
        let client2_rpc_received = Arc::new(AtomicUsize::new(0));
        let client2_rpc_received_clone = client2_rpc_received.clone();
        let _client2_listener = tokio::spawn(async move {
            while let Some(event) = client2_rpc_events.recv().await {
                if let RoomEvent::DataReceived { topic, .. } = event {
                    if topic.as_deref() == Some(RPC_TOPIC) {
                        client2_rpc_received_clone.fetch_add(1, Ordering::SeqCst);
                    }
                }
            }
        });

        Ok(Self {
            client1_rpc,
            client2_rpc_received,
            server_handle,
            _client2_listener,
        })
    }

    fn teardown(self) {
        self.server_handle.abort();
    }
}

// ---------------------------------------------------------------------------
// Shared fixtures
// ---------------------------------------------------------------------------

/// A LiveKit server for one scenario, with this process's log output routed through the RPC
/// traffic collector.
async fn a_livekit_server() -> Result<LiveKitTestkit> {
    let rpc_log_dir = std::env::temp_dir().join("tddy-livekit-test-logs");
    let inner = env_logger::Builder::new()
        .parse_default_env()
        .is_test(true)
        .build();
    let collector = tddy_livekit::rpc_log::RpcTrafficCollector::wrap_on(
        &rpc_log_dir,
        Box::new(inner),
        tddy_fs_testing::disk_fs(),
    )
    .expect("RPC traffic collector init");
    let _ = collector.install();
    log::debug!(
        "rpc_scenarios: RPC traffic log at {:?}",
        rpc_log_dir.join("rpc-traffic.log")
    );
    LiveKitTestkit::start().await
}

/// An echo server and a client in a room of their own, named after `scenario`.
async fn an_echo_harness(livekit: &LiveKitTestkit, scenario: &str) -> Result<TestHarness> {
    TestHarness::start(livekit, &LiveKitTestkit::unique_room(scenario)).await
}

/// One unary `Echo` of `message` over the harness's connection.
async fn echo(harness: &TestHarness, message: &str, context: &str) -> Result<EchoResponse> {
    echo_over(&harness.rpc_client, message, context).await
}

/// One unary `Echo` of `message` over `rpc_client`.
async fn echo_over(rpc_client: &RpcClient, message: &str, context: &str) -> Result<EchoResponse> {
    let request = EchoRequest {
        message: message.to_string(),
    };
    let response_bytes = rpc_client
        .call_unary("test.EchoService", "Echo", request.encode_to_vec())
        .await
        .map_err(|e| anyhow::anyhow!("{}: {}", context, e))?;
    Ok(EchoResponse::decode(&response_bytes[..])?)
}

/// Makes both participants connect the side they send on, which LiveKit does only at a participant's
/// first packet and which takes seconds. A scenario that bounds how soon an echo arrives calls this
/// first, so its bound measures the stream and not that connection.
async fn both_sides_have_sent(rpc_client: &RpcClient) -> Result<()> {
    echo_over(rpc_client, "connect", "connect both sides").await?;
    Ok(())
}

/// The `message` of every echoed frame until the stream ends, skipping the empty end-of-stream
/// frame.
async fn echoed_messages(
    mut rx: mpsc::Receiver<Result<Vec<u8>, tddy_rpc::Status>>,
) -> Result<Vec<String>> {
    let mut messages = Vec::new();
    while let Some(chunk) = rx.recv().await {
        let bytes = chunk.map_err(|e| anyhow::anyhow!("stream chunk: {}", e))?;
        if bytes.is_empty() {
            continue; // skip empty end-of-stream frame
        }
        messages.push(EchoResponse::decode(&bytes[..])?.message);
    }
    Ok(messages)
}

/// The next non-empty frame on `rx`, waiting at most `within`.
async fn next_non_empty_frame(
    rx: &mut mpsc::Receiver<Result<Vec<u8>, tddy_rpc::Status>>,
    within: Duration,
    waiting_for: &str,
) -> Result<Vec<u8>> {
    tokio::time::timeout(within, async {
        loop {
            let chunk = rx
                .recv()
                .await
                .ok_or_else(|| anyhow::anyhow!("receiver closed before {}", waiting_for))?;
            let bytes = chunk.map_err(|e| anyhow::anyhow!("{} error: {}", waiting_for, e))?;
            if !bytes.is_empty() {
                return Ok::<_, anyhow::Error>(bytes);
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("timeout waiting for {}", waiting_for))?
}

// ---------------------------------------------------------------------------
// Unary RPC scenarios
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn unary_calls_echo_empty_unicode_sequential_oversized_and_unknown() -> Result<()> {
    // Given an echo server and a client in a room of their own
    let livekit = a_livekit_server().await?;
    let harness = an_echo_harness(&livekit, "unary-scenarios").await?;

    // --- Echo returns the same message ---
    {
        log::info!("[rpc_scenarios] scenario: echo same message");

        // When
        let response = echo(&harness, "hello world", "echo same message").await?;

        // Then
        assert_eq!(response.message, "hello world");
        assert!(response.timestamp > 0);
    }

    // --- Echo empty message ---
    {
        log::debug!("scenario: echo empty message");

        // When
        let response = echo(&harness, "", "echo empty").await?;

        // Then
        assert_eq!(response.message, "");
    }

    // --- Echo special characters (Unicode, emoji) ---
    {
        log::debug!("scenario: echo unicode/emoji");

        // When
        let response = echo(&harness, "Hello 世界! 🌍 café", "echo special").await?;

        // Then
        assert_eq!(response.message, "Hello 世界! 🌍 café");
    }

    // --- Multiple sequential calls reuse the same connection ---
    {
        log::debug!("scenario: sequential calls");
        for i in 0..5 {
            let msg = format!("message {}", i);

            // When
            let response = echo(&harness, &msg, &format!("sequential {}", i)).await?;

            // Then
            assert_eq!(response.message, msg);
        }
    }

    // --- Echo a payload larger than LiveKit's negotiated packet limit (chunked transport) ---
    {
        // A ~370 KB message overflows the ~64 KB SCTP max in BOTH directions: the request
        // (client -> server) and the echoed response (server -> client) each get split into
        // chunk frames and reassembled. Before the chunking transport this publish wedged with
        // "data packet size exceeds the negotiated maximum message size" retried forever.
        log::info!("[rpc_scenarios] scenario: echo oversized (chunked) message");
        let oversized = "x".repeat(370_000);

        // When
        let response = echo(&harness, &oversized, "echo oversized").await?;

        // Then
        assert_eq!(response.message.len(), oversized.len());
        assert_eq!(response.message, oversized);
    }

    // --- Unknown service returns an RPC error with appropriate code (NOT_FOUND, not UNKNOWN) ---
    {
        log::debug!("scenario: unknown service");
        let request = EchoRequest {
            message: "test".to_string(),
        };

        // When
        let result = harness
            .rpc_client
            .call_unary("nonexistent.Service", "Echo", request.encode_to_vec())
            .await;

        // Then
        assert!(result.is_err(), "Expected error for unknown service");
        let err = result.unwrap_err();
        assert!(
            err.message.contains("Unknown service"),
            "Error should mention unknown service, got: {}",
            err.message
        );
        assert_eq!(
            err.code,
            Code::NotFound,
            "Error code should be NotFound (gRPC-like), got {:?}",
            err.code
        );
    }

    // --- Unknown method returns an RPC error with appropriate code (NOT_FOUND, not UNKNOWN) ---
    {
        log::debug!("scenario: unknown method");
        let request = EchoRequest {
            message: "test".to_string(),
        };

        // When
        let result = harness
            .rpc_client
            .call_unary(
                "test.EchoService",
                "NonExistentMethod",
                request.encode_to_vec(),
            )
            .await;

        // Then
        assert!(result.is_err(), "Expected error for unknown method");
        let err = result.unwrap_err();
        assert!(
            err.message.contains("Unknown method"),
            "Error should mention unknown method, got: {}",
            err.message
        );
        assert_eq!(
            err.code,
            Code::NotFound,
            "Error code should be NotFound (gRPC-like), got {:?}",
            err.code
        );
    }

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Server Streaming RPC scenarios
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn server_streams_deliver_in_order_and_refuse_unknown_services() -> Result<()> {
    // Given an echo server and a client in a room of their own
    let livekit = a_livekit_server().await?;
    let harness = an_echo_harness(&livekit, "stream-scenarios").await?;

    // --- Returns three messages with correct content ---
    {
        log::debug!("scenario: stream basic");
        let request = EchoRequest {
            message: "streaming".to_string(),
        };

        // When
        let rx = harness
            .rpc_client
            .call_server_stream(
                "test.EchoService",
                "EchoServerStream",
                request.encode_to_vec(),
            )
            .await
            .map_err(|e| anyhow::anyhow!("stream call: {}", e))?;
        let messages = echoed_messages(rx).await?;

        // Then
        assert_eq!(messages.len(), 3);
        assert_eq!(messages[0], "streaming #1");
        assert_eq!(messages[1], "streaming #2");
        assert_eq!(messages[2], "streaming #3");
    }

    // --- Messages arrive in order ---
    {
        log::debug!("scenario: stream ordering");
        let request = EchoRequest {
            message: "order test".to_string(),
        };

        // When
        let rx = harness
            .rpc_client
            .call_server_stream(
                "test.EchoService",
                "EchoServerStream",
                request.encode_to_vec(),
            )
            .await
            .map_err(|e| anyhow::anyhow!("stream order: {}", e))?;
        let sequence = echoed_messages(rx).await?;

        // Then
        for (i, msg) in sequence.iter().enumerate() {
            assert!(
                msg.ends_with(&format!("#{}", i + 1)),
                "Message {} should end with #{}, got: {}",
                i,
                i + 1,
                msg
            );
        }
    }

    // --- Unknown service returns an error through the stream ---
    {
        log::debug!("scenario: stream unknown service");
        let request = EchoRequest {
            message: "test".to_string(),
        };

        // When
        let mut rx = harness
            .rpc_client
            .call_server_stream(
                "nonexistent.Service",
                "EchoServerStream",
                request.encode_to_vec(),
            )
            .await
            .map_err(|e| anyhow::anyhow!("stream error call: {}", e))?;
        let first = rx.recv().await;

        // Then
        assert!(first.is_some(), "Should receive a response");
        let result = first.unwrap();
        assert!(result.is_err(), "Expected error for unknown service");
    }

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Client Streaming RPC scenarios
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn client_stream_concatenates() -> Result<()> {
    // Given an echo server and a client in a room of their own
    let livekit = a_livekit_server().await?;
    let harness = an_echo_harness(&livekit, "client-stream-scenarios").await?;
    log::debug!("scenario: client stream concatenates messages");
    let requests = [
        EchoRequest {
            message: "one".to_string(),
        },
        EchoRequest {
            message: "two".to_string(),
        },
        EchoRequest {
            message: "three".to_string(),
        },
    ];
    let request_bytes_list: Vec<Vec<u8>> = requests.iter().map(|r| r.encode_to_vec()).collect();

    // When the client streams three messages
    let response_bytes = harness
        .rpc_client
        .call_client_stream("test.EchoService", "EchoClientStream", request_bytes_list)
        .await
        .map_err(|e| anyhow::anyhow!("client stream: {}", e))?;

    // Then the server answers with them joined
    let response = EchoResponse::decode(&response_bytes[..])?;
    assert_eq!(response.message, "one | two | three");

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Bidirectional Streaming RPC scenarios
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn bidi_stream_echoes_each_message() -> Result<()> {
    // Given an echo server and a client in a room of their own
    let livekit = a_livekit_server().await?;
    let harness = an_echo_harness(&livekit, "bidi-stream-scenarios").await?;
    log::debug!("scenario: bidi stream echoes each message");
    let requests = [
        EchoRequest {
            message: "alpha".to_string(),
        },
        EchoRequest {
            message: "beta".to_string(),
        },
        EchoRequest {
            message: "gamma".to_string(),
        },
    ];
    let request_bytes_list: Vec<Vec<u8>> = requests.iter().map(|r| r.encode_to_vec()).collect();

    // When the client opens a bidi stream carrying three messages
    let rx = harness
        .rpc_client
        .call_bidi_stream("test.EchoService", "EchoBidiStream", request_bytes_list)
        .await
        .map_err(|e| anyhow::anyhow!("bidi stream: {}", e))?;
    let received = echoed_messages(rx).await?;

    // Then each is echoed with its sequence number
    assert_eq!(received.len(), 3);
    assert_eq!(received[0], "alpha #1");
    assert_eq!(received[1], "beta #2");
    assert_eq!(received[2], "gamma #3");

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Real-time streaming: server must process each message as it arrives,
// not wait for end_of_stream. Client sends msg1, receives echo, sends msg2, receives echo.
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn realtime_bidi_delivers_before_the_stream_closes() -> Result<()> {
    // Given an echo server and a client in a room of their own, both already sending
    let livekit = a_livekit_server().await?;
    let harness = an_echo_harness(&livekit, "realtime-stream-scenarios").await?;
    both_sides_have_sent(&harness.rpc_client).await?;
    log::debug!("scenario: real-time bidi stream - send one, receive echo, send next");

    // When the client sends one message and the stream stays open
    let (mut sender, mut rx) = harness
        .rpc_client
        .start_bidi_stream("test.EchoService", "EchoBidiStream")
        .map_err(|e| anyhow::anyhow!("start bidi stream: {}", e))?;
    sender
        .send(
            EchoRequest {
                message: "first".to_string(),
            }
            .encode_to_vec(),
            false,
        )
        .await
        .map_err(|e| anyhow::anyhow!("send first: {}", e))?;

    // Then its echo arrives before the stream is closed
    let first_echo = tokio::time::timeout(
        Duration::from_secs(3),
        rx.recv(),
    )
    .await
    .map_err(|_| anyhow::anyhow!("timeout waiting for first echo (server should process in real-time, not wait for end_of_stream)"))?
    .ok_or_else(|| anyhow::anyhow!("receiver closed before first echo"))?;
    let first_bytes = first_echo.map_err(|e| anyhow::anyhow!("first echo error: {}", e))?;
    let first_response = EchoResponse::decode(&first_bytes[..])?;
    assert_eq!(
        first_response.message, "first #1",
        "first message should be echoed in real-time with seq=1 before sending second"
    );

    // When the client sends the second, last, message
    sender
        .send(
            EchoRequest {
                message: "second".to_string(),
            }
            .encode_to_vec(),
            true,
        )
        .await
        .map_err(|e| anyhow::anyhow!("send second: {}", e))?;

    // Then it is echoed on the same stream instance
    let second_echo = next_non_empty_frame(&mut rx, Duration::from_secs(3), "second echo").await?;
    let second_response = EchoResponse::decode(&second_echo[..])?;
    assert_eq!(
        second_response.message, "second #2",
        "second message should be echoed with seq=2 (same Streaming instance)"
    );

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Response isolation: only requesting participant receives stream responses
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn responses_reach_only_the_caller() -> Result<()> {
    // Given an echo server with two clients in a room of their own
    let livekit = a_livekit_server().await?;
    let harness = ThreeParticipantHarness::start(
        &livekit,
        &LiveKitTestkit::unique_room("response-isolation"),
    )
    .await?;
    log::debug!("scenario: only requesting participant receives server stream responses");
    let request = EchoRequest {
        message: "isolated".to_string(),
    };

    // When the first client calls a server stream
    let rx = harness
        .client1_rpc
        .call_server_stream(
            "test.EchoService",
            "EchoServerStream",
            request.encode_to_vec(),
        )
        .await
        .map_err(|e| anyhow::anyhow!("stream call: {}", e))?;
    let messages = echoed_messages(rx).await?;

    // Then it gets the stream, and the second client receives no RPC traffic at all
    assert_eq!(messages.len(), 3);
    assert_eq!(messages[0], "isolated #1");
    assert_eq!(messages[1], "isolated #2");
    assert_eq!(messages[2], "isolated #3");

    let client2_received = harness.client2_rpc_received.load(Ordering::SeqCst);
    assert_eq!(
        client2_received,
        0,
        "client2 must not receive any RPC responses; only the requesting participant (client1) should get the stream"
    );

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Stateful bidi: verify single handler per session (reproduces session bug)
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn stateful_bidi_uses_a_single_handler() -> Result<()> {
    // Given a server counting its bidi handlers and a client in a room of their own
    let livekit = a_livekit_server().await?;
    let harness = CountingHarness::start(
        &livekit,
        &LiveKitTestkit::unique_room("stateful-bidi-scenarios"),
    )
    .await?;

    // Send 3 messages via real-time bidi stream. With correct session management,
    // one handler processes all 3 with incrementing seq. With the bug (new handler per
    // message), each response has seq=1 from a different handler.
    log::debug!("scenario: stateful bidi - single handler for all messages");

    // When the client sends three messages, awaiting each echo before the next
    let (mut sender, mut rx) = harness
        .rpc_client
        .start_bidi_stream("test.EchoService", "EchoBidiStream")
        .map_err(|e| anyhow::anyhow!("start bidi stream: {}", e))?;

    for (i, text) in ["first", "second", "third"].iter().enumerate() {
        let is_last = i == 2;
        sender
            .send(
                EchoRequest {
                    message: text.to_string(),
                }
                .encode_to_vec(),
                is_last,
            )
            .await
            .map_err(|e| anyhow::anyhow!("send {}: {}", text, e))?;

        let echo = next_non_empty_frame(
            &mut rx,
            Duration::from_secs(5),
            &format!(
                "echo of '{}' (handler_count={})",
                text,
                harness.handler_count.load(Ordering::SeqCst)
            ),
        )
        .await?;

        // Then every echo comes from the one handler, in sequence
        let response = EchoResponse::decode(&echo[..])?;
        assert_eq!(
            response.message,
            format!("handler=1 seq={} msg={}", i + 1, text),
            "message {} should come from handler=1 with seq={}",
            text,
            i + 1
        );
    }

    assert_eq!(
        harness.handler_count.load(Ordering::SeqCst),
        1,
        "exactly one bidi handler should be created for a single stream session"
    );

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Bidi input ordering: rapid sequential sends must not reorder on the server
// (regression: per-packet tokio::spawn could complete input_tx.send out of arrival order).
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn bidi_input_arrives_in_order_under_rapid_send() -> Result<()> {
    // Given a server counting its bidi handlers and a client in a room of their own
    let livekit = a_livekit_server().await?;
    let harness =
        CountingHarness::start(&livekit, &LiveKitTestkit::unique_room("bidi-input-order")).await?;
    log::debug!("scenario: bidi stream preserves message order under rapid send");
    const N: usize = 64;

    // When the client sends 64 messages back to back
    let (mut sender, rx) = harness
        .rpc_client
        .start_bidi_stream("test.EchoService", "EchoBidiStream")
        .map_err(|e| anyhow::anyhow!("start bidi stream: {}", e))?;
    for i in 0..N {
        let msg = format!("m{:03}", i);
        sender
            .send(EchoRequest { message: msg }.encode_to_vec(), i == N - 1)
            .await
            .map_err(|e| anyhow::anyhow!("send {}: {}", i, e))?;
    }
    let responses = echoed_messages(rx).await?;

    // Then the server saw them in the order they were sent, all on one handler
    assert_eq!(
        responses.len(),
        N,
        "expected {} echo responses; handler_count={}",
        N,
        harness.handler_count.load(Ordering::SeqCst)
    );
    for (i, response) in responses.iter().enumerate().take(N) {
        let expected = format!("handler=1 seq={} msg=m{:03}", i + 1, i);
        assert_eq!(
            *response, expected,
            "response index {} should match sequential handler output",
            i
        );
    }
    assert_eq!(
        harness.handler_count.load(Ordering::SeqCst),
        1,
        "exactly one bidi handler for the stream"
    );

    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Loopback tunnel: bidi StreamBytes dials session-host TCP (Codex OAuth path)
// ---------------------------------------------------------------------------

#[tokio::test]
#[serial]
async fn loopback_tunnel_answers_ping_pong() -> Result<()> {
    // Given a session host with a TCP echo on loopback, reached through the tunnel service
    let livekit = a_livekit_server().await?;
    let harness = LoopbackTunnelHarness::start(
        &livekit,
        &LiveKitTestkit::unique_room("loopback-tunnel-scenarios"),
    )
    .await?;
    log::debug!("scenario: loopback tunnel ping/pong over LiveKit bidi RPC");
    let first = TunnelChunk {
        open_port: harness.loopback_port as u32,
        data: vec![],
    };
    let second = TunnelChunk {
        open_port: 0,
        data: b"ping".to_vec(),
    };

    // When the client opens the tunnel and sends "ping"
    let mut rx = match harness
        .rpc_client
        .call_bidi_stream(
            "loopback_tunnel.LoopbackTunnelService",
            "StreamBytes",
            vec![first.encode_to_vec(), second.encode_to_vec()],
        )
        .await
    {
        Ok(rx) => rx,
        Err(e) => {
            harness.teardown();
            return Err(anyhow::anyhow!("loopback tunnel bidi: {}", e));
        }
    };

    let mut acc = Vec::new();
    let deadline = std::time::Instant::now() + Duration::from_secs(20);
    while acc.len() < 4 && std::time::Instant::now() < deadline {
        let next = tokio::time::timeout(Duration::from_secs(10), rx.recv()).await;
        match next {
            Ok(Some(Ok(bytes))) => {
                let chunk = TunnelChunk::decode(&bytes[..])?;
                acc.extend_from_slice(&chunk.data);
            }
            Ok(Some(Err(e))) => {
                harness.teardown();
                return Err(anyhow::anyhow!("loopback tunnel chunk error: {}", e));
            }
            Ok(None) => break,
            Err(_) => {
                harness.teardown();
                return Err(anyhow::anyhow!(
                    "timeout waiting for loopback tunnel response"
                ));
            }
        }
    }

    // Then "pong" comes back through it
    assert_eq!(acc.as_slice(), b"pong");
    harness.teardown();
    Ok(())
}

// ---------------------------------------------------------------------------
// Duplicate identity: second client with same identity disconnects first
// ---------------------------------------------------------------------------
//
// Reproduces: tddy-web presence room uses `web-${user.login}` as identity,
// which is fixed per user. Opening a second browser tab joins with the same
// identity, causing LiveKit to disconnect the first tab's presence connection.
#[tokio::test]
#[serial]
async fn a_duplicate_identity_replaces_the_earlier_participant() -> Result<()> {
    // Given a server and a first client joined under a fixed presence identity
    let livekit = a_livekit_server().await?;
    let room_name = &LiveKitTestkit::unique_room("duplicate-identity");
    let url = livekit.get_ws_url();

    let server_token = livekit.generate_token(room_name, SERVER_IDENTITY)?;
    let server = LiveKitParticipant::connect(
        &url,
        &server_token,
        EchoServiceServer::new(EchoServiceImpl),
        RoomOptions::default(),
        None,
        None,
    )
    .await?;
    let server_handle = tokio::spawn(async move { server.run().await });

    let duplicate_identity = "web-testuser";
    let client1_token = livekit.generate_token(room_name, duplicate_identity)?;
    let (client1_room, mut client1_events) =
        Room::connect(&url, &client1_token, RoomOptions::default())
            .await
            .map_err(|e| anyhow::anyhow!("client1 connect: {}", e))?;
    wait_for_participant(&client1_room, &mut client1_events, SERVER_IDENTITY).await?;

    let client1_disconnected = Arc::new(AtomicBool::new(false));
    let client1_disconnected_clone = client1_disconnected.clone();
    let mut client1_sub = client1_room.subscribe();
    tokio::spawn(async move {
        while let Some(event) = client1_sub.recv().await {
            if let RoomEvent::Disconnected { .. } = event {
                client1_disconnected_clone.store(true, Ordering::SeqCst);
            }
        }
    });

    // When a second client joins with the same identity
    let client2_token = livekit.generate_token(room_name, duplicate_identity)?;
    let (_client2_room, _) = Room::connect(&url, &client2_token, RoomOptions::default())
        .await
        .map_err(|e| anyhow::anyhow!("client2 connect with same identity: {}", e))?;

    tokio::time::sleep(Duration::from_secs(2)).await;

    // Then the first client is disconnected
    assert!(
        client1_disconnected.load(Ordering::SeqCst),
        "first client must be disconnected when a second client joins with the same identity \
         (simulates two browser tabs using presence identity 'web-{{login}}')"
    );

    server_handle.abort();
    Ok(())
}

/// Bidi stream stays usable across a delay with `run_with_reconnect` (single room connection,
/// no application timer reconnect).
#[tokio::test]
#[serial]
async fn bidi_stream_survives_delay_without_app_reconnect() -> Result<()> {
    // Given a server participant using run_with_reconnect and a client with an open bidi stream
    let inner = env_logger::Builder::new()
        .parse_default_env()
        .is_test(true)
        .build();
    let rpc_log_dir = std::env::temp_dir().join("tddy-livekit-test-logs-refresh");
    let collector = tddy_livekit::rpc_log::RpcTrafficCollector::wrap_on(
        &rpc_log_dir,
        Box::new(inner),
        tddy_fs_testing::disk_fs(),
    )
    .expect("RPC traffic collector init");
    let _ = collector.install();

    // When sending a message, waiting 2 seconds, then sending another message
    let livekit = LiveKitTestkit::start().await?;
    let url = livekit.get_ws_url();
    let room_name = &LiveKitTestkit::unique_room("bidi-token-refresh");

    let handler_count = Arc::new(AtomicUsize::new(0));
    let handler_count_clone = handler_count.clone();

    let token_gen = TokenGenerator::new(
        "devkey".to_string(),
        "secret".to_string(),
        room_name.to_string(),
        SERVER_IDENTITY.to_string(),
        Duration::from_secs(DEFAULT_LIVEKIT_JWT_TTL_SECS),
    );

    let service = CountingEchoService {
        bidi_handler_count: handler_count_clone,
    };
    let shutdown = Arc::new(AtomicBool::new(false));
    let shutdown_clone = shutdown.clone();
    let url_for_server = url.clone();
    let server_handle = tokio::spawn(async move {
        LiveKitParticipant::run_with_reconnect(
            &url_for_server,
            &token_gen,
            EchoServiceServer::new(service),
            RoomOptions::default(),
            shutdown_clone,
            None,
            None,
        )
        .await;
    });

    // Give the server participant time to join the room.
    tokio::time::sleep(Duration::from_millis(500)).await;

    let client_token = livekit.generate_token(room_name, CLIENT_IDENTITY)?;
    let (client_room, mut client_events) =
        Room::connect(&url, &client_token, RoomOptions::default())
            .await
            .map_err(|e| anyhow::anyhow!("client connect: {}", e))?;
    let rpc_events = client_room.subscribe();
    wait_for_participant(&client_room, &mut client_events, SERVER_IDENTITY).await?;
    let rpc_client = RpcClient::new(client_room, SERVER_IDENTITY.to_string(), rpc_events);
    both_sides_have_sent(&rpc_client).await?;

    let (mut sender, mut rx) = rpc_client
        .start_bidi_stream("test.EchoService", "EchoBidiStream")
        .map_err(|e| anyhow::anyhow!("start bidi stream: {}", e))?;

    sender
        .send(
            EchoRequest {
                message: "before-delay".to_string(),
            }
            .encode_to_vec(),
            false,
        )
        .await
        .map_err(|e| anyhow::anyhow!("send before-delay: {}", e))?;

    let first_echo = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let chunk = rx
                .recv()
                .await
                .ok_or_else(|| anyhow::anyhow!("receiver closed before first echo"))?;
            let bytes = chunk.map_err(|e| anyhow::anyhow!("first echo error: {}", e))?;
            if !bytes.is_empty() {
                return Ok::<_, anyhow::Error>(bytes);
            }
        }
    })
    .await
    .map_err(|_| anyhow::anyhow!("timeout waiting for first echo"))??;
    let first_response = EchoResponse::decode(&first_echo[..])?;
    assert!(
        first_response.message.contains("before-delay"),
        "first echo should contain 'before-delay', got: {}",
        first_response.message
    );
    log::info!("first echo OK: {}", first_response.message);

    tokio::time::sleep(Duration::from_secs(2)).await;

    sender
        .send(
            EchoRequest {
                message: "after-delay".to_string(),
            }
            .encode_to_vec(),
            true,
        )
        .await
        .map_err(|e| anyhow::anyhow!("send after-delay: {}", e))?;

    let second_echo = tokio::time::timeout(Duration::from_secs(5), async {
        loop {
            let chunk = rx
                .recv()
                .await
                .ok_or_else(|| anyhow::anyhow!("receiver closed before second echo"))?;
            let bytes = chunk.map_err(|e| anyhow::anyhow!("second echo error: {}", e))?;
            if !bytes.is_empty() {
                return Ok::<_, anyhow::Error>(bytes);
            }
        }
    })
    .await
    .map_err(|_| {
        anyhow::anyhow!(
            "timeout waiting for second echo (bidi_handler_count={})",
            handler_count.load(Ordering::SeqCst)
        )
    })??;
    // Then both echoes are received, proving the bidi stream remains alive across the delay
    let second_response = EchoResponse::decode(&second_echo[..])?;
    assert!(
        second_response.message.contains("after-delay"),
        "second echo should contain 'after-delay', got: {}",
        second_response.message
    );

    shutdown.store(true, Ordering::Relaxed);
    server_handle.abort();

    Ok(())
}
