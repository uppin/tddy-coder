//! When the connection a `ServerEngine` served ends, its host drops the engine — and every request
//! task the engine spawned must end with it, instead of pumping frames into an outgoing channel whose
//! drain retries each one against a dead connection (the 2026-12-04 Desktop incident).

use std::collections::HashMap;
use std::sync::Mutex;
use std::time::Duration;

use async_trait::async_trait;
use tddy_limits::LimitRegistry;
use tddy_rpc::envelope::{CallMetadata, RpcRequest};
use tddy_rpc::server_engine::{ServerEngine, IN_FLIGHT_LIMIT};
use tddy_rpc::{BidiStreamOutput, RpcMessage, RpcResult, RpcService, Status};
use tokio::sync::mpsc;
use tokio::time::timeout;

const A_PIPE: tddy_rpc::RequestTransport = tddy_rpc::RequestTransport::Pipe;
const A_CLIENT_EPOCH: u32 = 0x5f3a_91c2;
const A_PEER: &str = "web-alice";

type StreamItem = Result<Vec<u8>, Status>;

/// A server-streaming service whose frames the test produces; when the engine's forward ends it
/// drops the receiver, which the test sees as its sender closing.
struct TestDrivenStreams {
    channels: Mutex<HashMap<Vec<u8>, mpsc::Receiver<StreamItem>>>,
}

impl TestDrivenStreams {
    fn new() -> Self {
        Self {
            channels: Mutex::new(HashMap::new()),
        }
    }
    fn register(&self, payload: &[u8]) -> mpsc::Sender<StreamItem> {
        let (tx, rx) = mpsc::channel(8);
        self.channels.lock().unwrap().insert(payload.to_vec(), rx);
        tx
    }
}

#[async_trait]
impl RpcService for TestDrivenStreams {
    async fn handle_rpc(&self, _service: &str, _method: &str, message: &RpcMessage) -> RpcResult {
        let rx = self
            .channels
            .lock()
            .unwrap()
            .remove(&message.payload)
            .expect("a stream must be registered for this call's payload");
        RpcResult::ServerStream(Ok(rx))
    }

    async fn start_bidi_stream(
        &self,
        _service: &str,
        _method: &str,
        _metadata: tddy_rpc::RequestMetadata,
        _input_rx: mpsc::Receiver<RpcMessage>,
    ) -> Result<BidiStreamOutput, Status> {
        Err(Status::internal("not used by these tests"))
    }
}

fn a_streaming_request(request_id: i32, payload: &[u8]) -> RpcRequest {
    RpcRequest {
        request_id,
        request_message: payload.to_vec(),
        call_metadata: Some(CallMetadata {
            service: "terminal.TerminalService".to_string(),
            method: "StreamTerminalOutput".to_string(),
        }),
        metadata: None,
        end_of_stream: true,
        abort: false,
        sender_identity: None,
        client_epoch: A_CLIENT_EPOCH,
    }
}

async fn the_forward_has_ended(frames: &mpsc::Sender<StreamItem>) -> bool {
    timeout(Duration::from_secs(1), frames.closed())
        .await
        .is_ok()
}

/// The in-flight depth once it has stopped changing for want of work, within a second.
async fn settled_in_flight_depth(limits: &LimitRegistry, expected: u64) -> u64 {
    let deadline = tokio::time::Instant::now() + Duration::from_secs(1);
    while in_flight_depth(limits) != expected && tokio::time::Instant::now() < deadline {
        tokio::time::sleep(Duration::from_millis(5)).await;
    }
    in_flight_depth(limits)
}

fn in_flight_depth(limits: &LimitRegistry) -> u64 {
    limits
        .readings()
        .into_iter()
        .find(|r| r.name == IN_FLIGHT_LIMIT)
        .map_or(0, |r| r.depth)
}

#[tokio::test]
async fn dropping_the_server_engine_aborts_its_in_flight_streams() {
    // Given a streaming request in flight
    let service = TestDrivenStreams::new();
    let frames = service.register(b"terminal-output");
    let engine = ServerEngine::new(service, A_PIPE);
    let (tx, _rx) = mpsc::channel(8);
    engine
        .on_request(A_PEER, a_streaming_request(3, b"terminal-output"), tx)
        .await;

    // When the connection ends and its host drops the engine
    drop(engine);

    // Then
    assert!(
        the_forward_has_ended(&frames).await,
        "the forward outlived its engine"
    );
}

#[tokio::test]
async fn in_flight_requests_read_on_the_server_limit_and_return_to_zero() {
    // Given an engine counting into its own registry
    let limits = LimitRegistry::new();
    let service = TestDrivenStreams::new();
    let frames = service.register(b"terminal-output");
    let engine = ServerEngine::new(service, A_PIPE).with_limits(&limits);
    let (tx, _rx) = mpsc::channel(8);

    // When one streaming request runs, then its stream ends
    engine
        .on_request(A_PEER, a_streaming_request(3, b"terminal-output"), tx)
        .await;
    let while_running = in_flight_depth(&limits);
    drop(frames);

    // Then
    assert_eq!(
        (while_running, settled_in_flight_depth(&limits, 0).await),
        (1, 0)
    );
}
