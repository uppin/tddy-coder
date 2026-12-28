//! The peer-call port: what a daemon-side surface that may name only this interface holds to
//! forward calls to a peer daemon. [`CommonRoom`] implements it over the room it was built with;
//! the typed forwards the port's last two methods speak are [`crate::api::peer_calls`]'s.

use std::sync::Arc;
use std::time::Duration;

use tddy_rpc::Status;
use tddy_service_interface::proto::session_files::{
    HostDocumentChunk, ReadHostDocumentRequest, ReadHostDocumentResponse,
};
use tokio::sync::mpsc::UnboundedReceiver;

use crate::api::peer_calls::{forward_read_host_document, forward_stream_read_host_document};
use crate::api::peer_forwarding::CommonRoom;

/// The peer calls a daemon-side surface forwards to a peer daemon, as a port.
///
/// [`CommonRoom`] is the transport this port is over — the room a caller holds names the service,
/// the method and the deadline of every forward — and a caller that names the kernel only through
/// this crate holds [`PeerCalls`] instead of the room. The generic forwards are boxed forms of
/// [`CommonRoom`]'s: the unary call speaks bytes, and the server stream takes its frame decoder as
/// a boxed closure, so the port stays object-safe. The typed calls are the ones the subsystems
/// forward under their own proto types.
#[async_trait::async_trait]
pub trait PeerCalls: Send + Sync {
    /// Whether a peer can be reached at all right now.
    async fn is_connected(&self) -> bool;

    /// How long a forward to a peer waits for its answer.
    fn forward_timeout(&self) -> Duration;

    /// Forward a generic unary RPC: `service`/`method` on the peer named `peer_id`, `body` in,
    /// the answer's bytes out.
    async fn forward_to_peer(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Status>;

    /// Forward a generic **server-streaming** RPC, handing each frame the peer sends to the boxed
    /// `decode_frame` and relaying what it returns. A frame `decode_frame` refuses terminates the
    /// relayed stream with a status — never as a short but successful stream.
    async fn forward_server_stream(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
        decode_frame: Arc<dyn Fn(Vec<u8>) -> Result<Vec<u8>, Status> + Send + Sync>,
    ) -> Result<UnboundedReceiver<Result<Vec<u8>, Status>>, Status>;

    /// Forward **ReadHostDocument** to another daemon in the common room.
    async fn forward_read_host_document(
        &self,
        peer_instance_id: &str,
        request: &ReadHostDocumentRequest,
    ) -> Result<ReadHostDocumentResponse, Status>;

    /// Forward **StreamReadHostDocument** to another daemon in the common room, yielding the
    /// peer's document frames.
    async fn forward_stream_read_host_document(
        &self,
        peer_instance_id: &str,
        request: &ReadHostDocumentRequest,
    ) -> Result<UnboundedReceiver<Result<HostDocumentChunk, Status>>, Status>;
}

#[async_trait::async_trait]
impl PeerCalls for CommonRoom {
    async fn is_connected(&self) -> bool {
        CommonRoom::is_connected(self).await
    }

    fn forward_timeout(&self) -> Duration {
        CommonRoom::forward_timeout(self)
    }

    async fn forward_to_peer(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, Status> {
        CommonRoom::forward_to_peer(self, peer_id, service, method, body).await
    }

    async fn forward_server_stream(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
        decode_frame: Arc<dyn Fn(Vec<u8>) -> Result<Vec<u8>, Status> + Send + Sync>,
    ) -> Result<UnboundedReceiver<Result<Vec<u8>, Status>>, Status> {
        CommonRoom::forward_server_stream_to_peer(
            self,
            peer_id,
            service,
            method,
            body,
            move |bytes| (decode_frame)(bytes),
        )
        .await
    }

    async fn forward_read_host_document(
        &self,
        peer_instance_id: &str,
        request: &ReadHostDocumentRequest,
    ) -> Result<ReadHostDocumentResponse, Status> {
        forward_read_host_document(self, peer_instance_id, request).await
    }

    async fn forward_stream_read_host_document(
        &self,
        peer_instance_id: &str,
        request: &ReadHostDocumentRequest,
    ) -> Result<UnboundedReceiver<Result<HostDocumentChunk, Status>>, Status> {
        forward_stream_read_host_document(self, peer_instance_id, request).await
    }
}
