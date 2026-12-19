//! A departed peer's teardown never holds the engine — or the loop that feeds it — hostage
//! (`#deaf-peer` 2/5).
//!
//! 2026-12-12 the daemon's RPC participant went deaf for good: its serve loop awaited a departed
//! peer's teardown inline, the teardown awaited every aborted forward with no bound, and one
//! forward never finished — it was inside a blocking call, where a tokio abort cannot land.
//!
//! The stuck forward here is a handler that blocks its thread on a std channel the test owns, so a
//! tokio abort cannot reach it either; dropping the fixture's sender releases it. The runtime is
//! multi-threaded because that forward occupies a whole worker. No test sleeps.

use std::sync::{mpsc as std_mpsc, Arc, Mutex};
use std::time::{Duration, Instant};

use async_trait::async_trait;
use tddy_rpc::envelope::{CallMetadata, RpcRequest, RpcResponse};
use tddy_rpc::server_engine::ServerEngine;
use tddy_rpc::{BidiStreamOutput, RpcMessage, RpcResult, RpcService, Status};
use tokio::sync::{mpsc, oneshot};
use tokio::time::timeout;

const A_PIPE: tddy_rpc::RequestTransport = tddy_rpc::RequestTransport::Pipe;
const A_CLIENT_EPOCH: u32 = 0x5f3a_91c2;
const THE_DEPARTING_PEER: &str = "daemon-mantas-udoo-ros";
const A_STAYING_PEER: &str = "web-bob";
const THE_STUCK_METHOD: &str = "ResolveWorkItemBase";
const AN_ANSWERED_METHOD: &str = "Echo";
/// Answers only once the test notifies it — a forward still in flight, but abortable.
const A_HELD_METHOD: &str = "StreamTerminalOutput";

/// Short, so the tests are quick; the production bound is `PEER_TEARDOWN_BOUND`.
const A_TEARDOWN_BOUND: Duration = Duration::from_millis(200);
/// Far longer than the bound: a teardown still running at this point was never bounded.
const AN_UNBOUNDED_TEARDOWN: Duration = Duration::from_secs(10);

// ---------------------------------------------------------------------------
// Fakes
// ---------------------------------------------------------------------------

/// A service whose `ResolveWorkItemBase` blocks its thread until the test releases it — the shape
/// of a forward inside a blocking `git fetch` — and which answers every other method at once.
struct AServiceWithAStuckMethod {
    stuck_started: Mutex<Option<oneshot::Sender<()>>>,
    release: Arc<Mutex<std_mpsc::Receiver<()>>>,
    held: Arc<tokio::sync::Notify>,
}

/// Holds the stuck handler; dropping it lets the handler return.
struct Release(#[allow(dead_code)] std_mpsc::Sender<()>);

impl AServiceWithAStuckMethod {
    fn new() -> (Self, oneshot::Receiver<()>, Release) {
        let (started_tx, started) = oneshot::channel();
        let (release_tx, release_rx) = std_mpsc::channel();
        (
            Self {
                stuck_started: Mutex::new(Some(started_tx)),
                release: Arc::new(Mutex::new(release_rx)),
                held: Arc::new(tokio::sync::Notify::new()),
            },
            started,
            Release(release_tx),
        )
    }

    /// Lets the held call answer (a stored permit, so it may arrive before the call waits).
    fn held_calls(&self) -> Arc<tokio::sync::Notify> {
        self.held.clone()
    }
}

#[async_trait]
impl RpcService for AServiceWithAStuckMethod {
    async fn handle_rpc(&self, _service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        if method == THE_STUCK_METHOD {
            if let Some(started) = self.stuck_started.lock().unwrap().take() {
                let _ = started.send(());
            }
            // Blocks the worker thread, ignoring any abort, until the test drops its `Release`.
            let _ = self.release.lock().unwrap().recv();
            return RpcResult::Unary(Err(Status::internal("released")));
        }
        if method == A_HELD_METHOD {
            self.held.notified().await;
        }
        RpcResult::Unary(Ok(message.payload.clone()))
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

fn a_call(request_id: i32, method: &str, payload: &[u8]) -> RpcRequest {
    RpcRequest {
        request_id,
        request_message: payload.to_vec(),
        call_metadata: Some(CallMetadata {
            service: "work_queue.WorkQueueService".to_string(),
            method: method.to_string(),
        }),
        metadata: None,
        end_of_stream: true,
        abort: false,
        sender_identity: None,
        client_epoch: A_CLIENT_EPOCH,
    }
}

async fn a_running_stuck_forward(started: oneshot::Receiver<()>) {
    timeout(Duration::from_secs(5), started)
        .await
        .expect("the stuck handler must start")
        .expect("the start signal must not be dropped");
}

async fn the_answer_to(
    rx: &mut mpsc::Receiver<(String, RpcResponse)>,
    peer: &str,
    request_id: i32,
) -> RpcResponse {
    loop {
        let (to, response) = timeout(Duration::from_secs(5), rx.recv())
            .await
            .expect("an answer must be published")
            .expect("the outgoing channel must not close");
        if to == peer && response.request_id == request_id {
            return response;
        }
    }
}

// ---------------------------------------------------------------------------

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_departed_peers_forward_that_ignores_its_abort_does_not_hold_teardown_past_the_bound() {
    // Given a departing peer with a forward stuck in a blocking call
    let (service, started, _release) = AServiceWithAStuckMethod::new();
    let engine = ServerEngine::new(service, A_PIPE);
    let (tx, _rx) = mpsc::channel(8);
    engine
        .on_request(THE_DEPARTING_PEER, a_call(7, THE_STUCK_METHOD, b"base"), tx)
        .await;
    a_running_stuck_forward(started).await;

    // When the peer is detached and its teardown finished under a bound
    let began = Instant::now();
    let teardown = engine.detach_peer(THE_DEPARTING_PEER).await;
    let left_running = timeout(AN_UNBOUNDED_TEARDOWN, teardown.finish(A_TEARDOWN_BOUND))
        .await
        .expect("teardown waited on a forward that cannot be aborted");

    // Then it returned at the bound, naming the forward it had to leave behind
    assert!(
        began.elapsed() >= A_TEARDOWN_BOUND,
        "it gave the forward the bound first"
    );
    assert_eq!(
        left_running,
        vec![format!("work_queue.WorkQueueService/{THE_STUCK_METHOD}")]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn the_engine_answers_the_next_call_while_a_departed_peers_forward_is_still_stuck() {
    // Given a departed peer whose stuck forward was left behind by its teardown
    let (service, started, _release) = AServiceWithAStuckMethod::new();
    let engine = ServerEngine::new(service, A_PIPE);
    let (tx, mut rx) = mpsc::channel(8);
    engine
        .on_request(
            THE_DEPARTING_PEER,
            a_call(7, THE_STUCK_METHOD, b"base"),
            tx.clone(),
        )
        .await;
    a_running_stuck_forward(started).await;
    let teardown = engine.detach_peer(THE_DEPARTING_PEER).await;
    tokio::spawn(teardown.finish(A_TEARDOWN_BOUND));

    // When another peer calls
    engine
        .on_request(A_STAYING_PEER, a_call(1, AN_ANSWERED_METHOD, b"ping"), tx)
        .await;

    // Then it is answered while the stuck forward is still blocked
    let answer = the_answer_to(&mut rx, A_STAYING_PEER, 1).await;
    assert_eq!(answer.response_message, b"ping");
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_peer_that_reconnects_keeps_the_forwards_it_opened_after_it_was_detached() {
    // Given a peer detached while one of its forwards is stuck
    let (service, started, _release) = AServiceWithAStuckMethod::new();
    let held = service.held_calls();
    let engine = ServerEngine::new(service, A_PIPE);
    let (tx, mut rx) = mpsc::channel(8);
    engine
        .on_request(
            THE_DEPARTING_PEER,
            a_call(7, THE_STUCK_METHOD, b"base"),
            tx.clone(),
        )
        .await;
    a_running_stuck_forward(started).await;
    let teardown = engine.detach_peer(THE_DEPARTING_PEER).await;

    // When it reconnects under the same identity, opens a call that is still in flight when the
    // old teardown finishes, and that call is then allowed to answer
    engine
        .on_request(THE_DEPARTING_PEER, a_call(8, A_HELD_METHOD, b"again"), tx)
        .await;
    let _ = timeout(AN_UNBOUNDED_TEARDOWN, teardown.finish(A_TEARDOWN_BOUND))
        .await
        .expect("the old teardown ends at its bound");
    held.notify_one();

    // Then the new call answers: the old teardown never held the forward opened after it
    let answer = the_answer_to(&mut rx, THE_DEPARTING_PEER, 8).await;
    assert_eq!(answer.response_message, b"again");
}
