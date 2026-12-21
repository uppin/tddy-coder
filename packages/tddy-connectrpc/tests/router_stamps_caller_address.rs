//! Acceptance: the Connect router stamps who sent each HTTP request (`#vault-prompt` 1/5).
//!
//! A credential passphrase is accepted only from this machine, which a service can decide only if
//! the router tells it the connection's peer and whether a proxy relayed the request. Both are
//! stamped by the router from the connection and the headers — never read from the body.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use axum::body::Body;
use axum::extract::ConnectInfo;
use axum::http::{Request, StatusCode};
use pretty_assertions::assert_eq;
use tddy_connectrpc::connect_router;
use tddy_rpc::{HttpCaller, RequestMetadata, RpcBridge, RpcMessage, RpcResult, RpcService};
use tower::ServiceExt;

/// A service that answers every call with an empty message and keeps the metadata it was handed.
#[derive(Clone, Default)]
struct RecordingService {
    seen: Arc<Mutex<Vec<RequestMetadata>>>,
}

#[async_trait]
impl RpcService for RecordingService {
    async fn handle_rpc(&self, _service: &str, _method: &str, message: &RpcMessage) -> RpcResult {
        self.seen
            .lock()
            .expect("the record")
            .push(message.metadata.clone());
        RpcResult::Unary(Ok(Vec::new()))
    }
}

/// A unary call from `peer`, with `headers`, through a router that knows the connection.
async fn a_call_from(peer: &str, headers: &[(&str, &str)]) -> Option<HttpCaller> {
    let service = RecordingService::default();
    let app = connect_router(RpcBridge::new(service.clone()));
    let mut request = Request::builder()
        .method("POST")
        .uri("/rpc/test.Recorder/Record")
        .header("Content-Type", "application/proto")
        .header("Connect-Protocol-Version", "1");
    for (name, value) in headers {
        request = request.header(*name, *value);
    }
    let mut request = request.body(Body::empty()).expect("a request");
    request
        .extensions_mut()
        .insert(ConnectInfo(peer.parse::<SocketAddr>().expect("an address")));

    let response = app.oneshot(request).await.expect("a response");
    assert_eq!(response.status(), StatusCode::OK);
    let seen = service.seen.lock().expect("the record");
    assert_eq!(seen.len(), 1, "the service was called once");
    seen[0].http_caller()
}

#[tokio::test]
async fn the_router_stamps_the_connection_peer_and_the_forwarding_header() {
    // Given calls from a loopback peer — one direct, two relayed by a proxy — and one from the LAN
    let direct = a_call_from("127.0.0.1:51234", &[]).await;
    let x_forwarded = a_call_from("127.0.0.1:51235", &[("X-Forwarded-For", "192.168.1.20")]).await;
    let forwarded = a_call_from("[::1]:51236", &[("Forwarded", "for=192.168.1.20")]).await;
    let lan = a_call_from("192.168.1.20:51237", &[]).await;

    // Then each service call carries the connection's peer and whether a proxy relayed it
    let peer = |raw: &str| raw.parse::<SocketAddr>().expect("an address");
    assert_eq!(
        vec![direct, x_forwarded, forwarded, lan],
        vec![
            Some(HttpCaller {
                peer: peer("127.0.0.1:51234"),
                forwarded: false
            }),
            Some(HttpCaller {
                peer: peer("127.0.0.1:51235"),
                forwarded: true
            }),
            Some(HttpCaller {
                peer: peer("[::1]:51236"),
                forwarded: true
            }),
            Some(HttpCaller {
                peer: peer("192.168.1.20:51237"),
                forwarded: false
            }),
        ]
    );
}
