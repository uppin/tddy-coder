//! [`StdioEndpoint`] as the [`StdioFraming`] port, for the wiring that hands it to the crates that
//! talk over a socket or a pipe.

use std::sync::Arc;

use tddy_rpc::{RequestTransport, RpcService};
use tddy_stdio_contract::{Framing, Reader, StdioConnection, StdioFraming, Writer};

use crate::StdioEndpoint;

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
