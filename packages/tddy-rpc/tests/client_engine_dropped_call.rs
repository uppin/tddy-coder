//! A call whose caller gave up — dropped its future, or its stream receiver — is forgotten by the
//! client engine, instead of waiting in its pending map for a reply for as long as the connection
//! lives. (`docs/dev/todo/2026-11-07-rpc-dropped-call-leaves-pending-entry.md`.)

use tddy_limits::LimitRegistry;
use tddy_rpc::client_engine::{ClientEngine, PENDING_LIMIT};
use tddy_rpc::envelope::{RpcRequest, RpcResponse};

fn a_response_to(request: &RpcRequest, payload: &[u8]) -> RpcResponse {
    RpcResponse {
        request_id: request.request_id,
        response_message: payload.to_vec(),
        metadata: None,
        end_of_stream: true,
        error: None,
        trailers: None,
        client_epoch: request.client_epoch,
        call_metadata: request.call_metadata.clone(),
    }
}

fn pending_depth(limits: &LimitRegistry) -> u64 {
    limits
        .readings()
        .into_iter()
        .find(|r| r.name == PENDING_LIMIT)
        .map_or(0, |r| r.depth)
}

#[test]
fn a_unary_call_dropped_before_its_reply_leaves_no_pending_entry() {
    // Given two unary calls in flight
    let engine = ClientEngine::new("daemon-a");
    let (_kept, _kept_rx) =
        engine.begin_unary("session.SessionService", "ListSessions", b"a".to_vec());
    let (_dropped, dropped_rx) =
        engine.begin_unary("session.SessionService", "ListSessions", b"b".to_vec());

    // When one caller gives up
    drop(dropped_rx);

    // Then
    assert_eq!(engine.pending_calls(), 1);
}

#[test]
fn a_server_stream_whose_receiver_is_dropped_leaves_no_pending_entry() {
    // Given a streaming call in flight
    let engine = ClientEngine::new("daemon-a");
    let (_request, stream_rx) = engine.begin_stream(
        "terminal.TerminalService",
        "StreamTerminalOutput",
        b"t".to_vec(),
    );

    // When its caller stops reading
    drop(stream_rx);

    // Then
    assert_eq!(engine.pending_calls(), 0);
}

#[tokio::test]
async fn a_reply_arriving_after_its_call_was_dropped_is_ignored_and_forgets_nothing_else() {
    // Given one dropped call and one live one
    let engine = ClientEngine::new("daemon-a");
    let (dropped, dropped_rx) =
        engine.begin_unary("session.SessionService", "ListSessions", b"a".to_vec());
    let (_live, live_rx) =
        engine.begin_unary("session.SessionService", "ListSessions", b"b".to_vec());
    drop(dropped_rx);

    // When the dropped call's reply arrives late
    engine.on_response(a_response_to(&dropped, b"late")).await;

    // Then the live call is still pending and the late reply went nowhere
    assert_eq!(engine.pending_calls(), 1);
    drop(live_rx);
}

#[test]
fn pending_calls_read_on_the_client_pending_limit() {
    // Given an engine counting into its own registry
    let limits = LimitRegistry::new();
    let engine = ClientEngine::new("daemon-a").with_limits(&limits);

    // When two calls are pending and one is dropped
    let (_kept, _kept_rx) =
        engine.begin_unary("session.SessionService", "ListSessions", b"a".to_vec());
    let (_dropped, dropped_rx) =
        engine.begin_unary("session.SessionService", "ListSessions", b"b".to_vec());
    drop(dropped_rx);
    let _ = engine.pending_calls();

    // Then
    assert_eq!(pending_depth(&limits), 1);
}
