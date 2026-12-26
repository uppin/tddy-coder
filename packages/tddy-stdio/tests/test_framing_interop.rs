//! The framing the tests of other crates use (`tddy-stdio-testing`) speaks the wire of the endpoint
//! production uses.

use std::sync::Arc;

use tddy_rpc::{RequestTransport, RpcMessage, RpcResult, RpcService, Status};
use tddy_stdio_contract::{Framing, StdioConnection};

struct Echo;

#[async_trait::async_trait]
impl RpcService for Echo {
    async fn handle_rpc(&self, _service: &str, method: &str, message: &RpcMessage) -> RpcResult {
        match method {
            "Echo" => RpcResult::Unary(Ok(message.payload.clone())),
            _ => RpcResult::Unary(Err(Status::unimplemented("no such method"))),
        }
    }
}

fn open(framing: &Framing, stream: tokio::io::DuplexStream) -> StdioConnection {
    let (reader, writer) = tokio::io::split(stream);
    framing.open(
        Box::new(reader),
        Box::new(writer),
        Arc::new(Echo),
        RequestTransport::Pipe,
    )
}

#[tokio::test]
async fn each_framing_calls_the_service_the_other_one_hosts() {
    // Given the production framing on one end of a pipe and the test framing on the other
    let (near, far) = tokio::io::duplex(1024);
    let production = open(&tddy_stdio::framing(), near);
    let test = open(&tddy_stdio_testing::framing(), far);
    tokio::spawn(production.run);
    tokio::spawn(test.run);

    // When each calls the other
    let from_production = production
        .client
        .call_unary("test.EchoService", "Echo", b"from production".to_vec())
        .await;
    let from_test = test
        .client
        .call_unary("test.EchoService", "Echo", b"from test".to_vec())
        .await;

    // Then both are answered
    assert_eq!(from_production.unwrap(), b"from production".to_vec());
    assert_eq!(from_test.unwrap(), b"from test".to_vec());
}
