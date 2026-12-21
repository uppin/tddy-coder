//! Acceptance: the daemon's web server hands every RPC its connection's peer, so a loopback caller
//! is known to be on this machine (`#vault-prompt` 1/5).

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use tddy_rpc::{
    caller_locality, CallerLocality, RequestMetadata, RpcBridge, RpcMessage, RpcResult, RpcService,
};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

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

/// The status line of a unary Connect call to `port` over a fresh loopback connection.
async fn a_unary_call_to(port: u16) -> String {
    let mut stream = tokio::net::TcpStream::connect(("127.0.0.1", port))
        .await
        .expect("the server answers");
    stream
        .write_all(
            b"POST /rpc/test.Recorder/Record HTTP/1.1\r\nHost: localhost\r\n\
              Content-Type: application/proto\r\nConnect-Protocol-Version: 1\r\n\
              Content-Length: 0\r\nConnection: close\r\n\r\n",
        )
        .await
        .expect("the request is sent");
    let mut response = Vec::new();
    stream
        .read_to_end(&mut response)
        .await
        .expect("the response is read");
    String::from_utf8_lossy(&response)
        .lines()
        .next()
        .unwrap_or_default()
        .to_string()
}

#[tokio::test]
async fn the_web_server_hands_each_rpc_its_loopback_peer() {
    // Given the daemon's web server on a bound loopback listener, serving a recording RPC service
    let bundle = tempfile::tempdir().expect("a bundle dir");
    std::fs::write(bundle.path().join("index.html"), "<!doctype html>").expect("index.html");
    let listener = tokio::net::TcpListener::bind("127.0.0.1:0")
        .await
        .expect("a loopback port");
    let port = listener.local_addr().expect("its address").port();
    let service = RecordingService::default();
    let rpc = tddy_connectrpc::connect_router(RpcBridge::new(service.clone()));
    let (stop, stopped) = tokio::sync::oneshot::channel::<()>();
    let server = tokio::spawn(tddy_coder::web_server::serve_web_bundle_on(
        listener,
        bundle.path().to_path_buf(),
        Some(rpc),
        None,
        async move {
            let _ = stopped.await;
        },
    ));

    // When a call arrives over loopback
    let status = a_unary_call_to(port).await;

    // Then the service saw a loopback peer, which is this machine
    let seen: Vec<_> = service
        .seen
        .lock()
        .expect("the record")
        .iter()
        .map(|metadata| {
            (
                metadata
                    .http_caller()
                    .map(|caller| caller.peer.ip().is_loopback()),
                caller_locality(metadata),
            )
        })
        .collect();
    assert_eq!(
        (status.as_str(), seen),
        (
            "HTTP/1.1 200 OK",
            vec![(Some(true), CallerLocality::ThisMachine)]
        )
    );
    let _ = stop.send(());
    let _ = server.await;
}
