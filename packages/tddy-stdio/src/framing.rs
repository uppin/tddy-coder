//! [`StdioEndpoint`] as the [`StdioFraming`] port, for the wiring that hands it to the crates that
//! talk over a socket or a pipe.

use std::sync::Arc;

use tddy_rpc::{RequestTransport, RpcService, Status};
use tddy_stdio_contract::{
    BidiSender, BidiStream, Framing, Reader, StdioClient, StdioConnection, StdioFraming, Writer,
};

use crate::{StdioBidiSender, StdioEndpoint, StdioRpcClient};

/// The framed endpoint of this crate, as the value a caller passes down.
pub fn framing() -> Framing {
    Arc::new(EndpointFraming)
}

#[derive(Debug)]
struct EndpointFraming;

impl StdioFraming for EndpointFraming {
    fn open(
        &self,
        reader: Reader,
        writer: Writer,
        service: Arc<dyn RpcService>,
        transport: RequestTransport,
    ) -> StdioConnection {
        let (client, endpoint) = StdioEndpoint::from_duplex(reader, writer, service, transport);
        let (started_tx, started) = tokio::sync::oneshot::channel();
        let endpoint = endpoint.signal_start_ready(started_tx);
        StdioConnection {
            client,
            run: Box::pin(endpoint.run()),
            started,
        }
    }
}

impl StdioClient for StdioRpcClient {
    fn start_bidi_stream(&self, service: &str, method: &str) -> Result<BidiStream<'_>, Status> {
        let (sender, answers) = StdioRpcClient::start_bidi_stream(self, service, method)?;
        Ok((Box::new(sender), answers))
    }
}

#[async_trait::async_trait]
impl BidiSender for StdioBidiSender<'_> {
    async fn send(&mut self, request: Vec<u8>, end_of_stream: bool) -> Result<(), Status> {
        StdioBidiSender::send(self, request, end_of_stream).await
    }
}
