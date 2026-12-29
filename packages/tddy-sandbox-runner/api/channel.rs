//! The in-jail `SessionChannel`, as a host opens it.

use std::pin::Pin;

use async_trait::async_trait;
use futures_util::Stream;
use tddy_service_interface::proto::sandbox::SessionFrame;
use tokio_stream::{wrappers::ReceiverStream, StreamExt};

/// gRPC client for the in-jail `SandboxService`, over either a TCP or an AF_UNIX `Channel`.
pub type SandboxClient =
    tddy_service_interface::tonic_sandbox::sandbox_service_client::SandboxServiceClient<
        tonic::transport::Channel,
    >;

/// A decoded `SessionFrame` stream, transport-erased — either a tonic `Streaming<SessionFrame>`
/// or a decoded `tddy-stdio` bidi stream (see [`SessionChannelClient`]).
pub type SessionFrameStream = Pin<Box<dyn Stream<Item = Result<SessionFrame, String>> + Send>>;

/// Opens the in-jail `SessionChannel` bidi call, transport-agnostically. [`run_host_relay`] is
/// otherwise entirely transport-agnostic already (it only ever touches plain `SessionFrame`
/// structs, shared by both the tonic and stdio/`tddy-rpc` transports since `sandbox.proto`'s
/// message types are `extern_path`-unified across both codegen passes) — this is the one seam
/// where the transports genuinely differ (a typed tonic bidi call vs. `tddy-rpc`'s untyped
/// `call_unary`/`start_bidi_stream` interface, which has no generated client stub).
#[async_trait]
pub trait SessionChannelClient: Send {
    async fn open_session_channel(
        &mut self,
        outbound: ReceiverStream<SessionFrame>,
    ) -> Result<SessionFrameStream, String>;
}

#[async_trait]
impl SessionChannelClient for SandboxClient {
    async fn open_session_channel(
        &mut self,
        outbound: ReceiverStream<SessionFrame>,
    ) -> Result<SessionFrameStream, String> {
        let stream = self
            .session_channel(outbound)
            .await
            .map_err(|e| format!("open session channel: {e}"))?
            .into_inner();
        Ok(Box::pin(stream.map(|r| r.map_err(|e| e.to_string()))))
    }
}

#[async_trait]
impl<T: SessionChannelClient + ?Sized> SessionChannelClient for Box<T> {
    async fn open_session_channel(
        &mut self,
        outbound: ReceiverStream<SessionFrame>,
    ) -> Result<SessionFrameStream, String> {
        (**self).open_session_channel(outbound).await
    }
}
