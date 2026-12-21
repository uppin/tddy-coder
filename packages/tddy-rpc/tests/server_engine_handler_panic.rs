//! Regression: a handler that panics still answers its caller.
//!
//! Each request runs in its own spawned task. A panic in the handler used to end that task with
//! nothing published, so the caller — a browser over LiveKit with no deadline on the call — waited
//! forever (radxa-cm5-io, 2026-12-21: `AddProjectToHost` panicked in the clone-key settle and the
//! "Add to host" button stayed on "Adding…"). The engine must turn the panic into an `INTERNAL`
//! error response for that request, and keep serving the next one.

use std::time::Duration;

use async_trait::async_trait;
use tddy_rpc::envelope::{CallMetadata, RpcRequest};
use tddy_rpc::server_engine::ServerEngine;
use tddy_rpc::{RpcMessage, RpcResult, RpcService};
use tokio::sync::mpsc;
use tokio::time::timeout;

/// These tests are about dispatch, not about where a request came from; the engine under test
/// models a host reading a pipe.
const A_PIPE: tddy_rpc::RequestTransport = tddy_rpc::RequestTransport::Pipe;

const A_CLIENT_EPOCH: u32 = 0x5f3a_91c2;
const A_PEER: &str = "web-alice";

/// How long a test waits for a response that must arrive. Generous: it bounds a failure, it is
/// never waited out by a passing run.
const RESPONSE_BOUND: Duration = Duration::from_secs(10);

/// Panics on `test.Service/Panic`, echoes the payload on every other method.
struct PanicsOnOneMethod;

#[async_trait]
impl RpcService for PanicsOnOneMethod {
    async fn handle_rpc(&self, _service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        if method == "Panic" {
            panic!("the handler broke an invariant");
        }
        RpcResult::Unary(Ok(message.payload.clone()))
    }
}

fn a_unary_request(request_id: i32, method: &str, payload: &[u8]) -> RpcRequest {
    RpcRequest {
        request_id,
        request_message: payload.to_vec(),
        call_metadata: Some(CallMetadata {
            service: "test.Service".to_string(),
            method: method.to_string(),
        }),
        metadata: None,
        end_of_stream: true,
        abort: false,
        sender_identity: None,
        client_epoch: A_CLIENT_EPOCH,
    }
}

#[tokio::test]
async fn a_unary_handler_that_panics_answers_its_caller_with_an_internal_error() {
    // Given an engine whose handler panics on one method
    let engine = ServerEngine::new(PanicsOnOneMethod, A_PIPE);
    let (outgoing_tx, mut outgoing_rx) = mpsc::channel(8);

    // When a peer calls that method
    engine
        .on_request(A_PEER, a_unary_request(7, "Panic", b"x"), outgoing_tx)
        .await;

    // Then the peer is answered: one final INTERNAL error for that request, naming the method
    let (peer, response) = timeout(RESPONSE_BOUND, outgoing_rx.recv())
        .await
        .expect("a panicking handler must still answer within the bound")
        .expect("the engine published nothing for a panicking handler");
    assert_eq!(peer, A_PEER);
    assert_eq!(response.request_id, 7);
    assert_eq!(response.client_epoch, A_CLIENT_EPOCH);
    assert!(response.end_of_stream);
    let error = response.error.expect("the answer is an error");
    assert_eq!(error.code, "INTERNAL");
    assert!(
        error.message.contains("test.Service/Panic"),
        "the error names the call that failed: {}",
        error.message
    );
}

#[tokio::test]
async fn the_engine_keeps_serving_after_a_handler_panicked() {
    // Given an engine whose handler has just panicked on one call
    let engine = ServerEngine::new(PanicsOnOneMethod, A_PIPE);
    let (outgoing_tx, mut outgoing_rx) = mpsc::channel(8);
    engine
        .on_request(
            A_PEER,
            a_unary_request(1, "Panic", b"x"),
            outgoing_tx.clone(),
        )
        .await;
    let (_, failed) = timeout(RESPONSE_BOUND, outgoing_rx.recv())
        .await
        .expect("the panicking call is answered within the bound")
        .expect("the panicking call is answered");
    assert!(failed.error.is_some());

    // When the same peer makes an ordinary call
    engine
        .on_request(
            A_PEER,
            a_unary_request(2, "Echo", b"still here"),
            outgoing_tx,
        )
        .await;

    // Then it is answered normally
    let (_, response) = timeout(RESPONSE_BOUND, outgoing_rx.recv())
        .await
        .expect("the next call is answered within the bound")
        .expect("the next call is answered");
    assert_eq!(response.request_id, 2);
    assert_eq!(response.response_message, b"still here");
    assert!(response.error.is_none());
}
