//! Serving a request on the peer a [`PeerRouting`] addresses it to: the request is encoded, carried
//! through the common room, and the peer's answer decoded.
//!
//! The routing decision is [`PeerRouting`]'s; the connection is the common room's
//! ([`tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom`]), so nothing here opens one.

use std::future::Future;

use prost::Message;
use tddy_daemon_kernel_api::api::peer_forwarding::PeerRoute;
use tddy_rpc::Status;
use tokio::sync::mpsc::UnboundedReceiver;

use crate::api::peer_routing::PeerRouting;

/// The frames of a stream a peer serves.
pub type PeerFrames<Frame> = UnboundedReceiver<Result<Frame, Status>>;

/// Forwarding over a [`PeerRouting`].
pub trait PeerForwarding {
    /// Serve a unary RPC on the daemon its `daemon_instance_id` names, when that is not this one.
    ///
    /// `Ok(None)` means the call is this daemon's own to serve — an empty id, or this daemon's id.
    /// `rpc_name` is the proto method name, so a forwarded call lands on the same handler there.
    ///
    /// `service` is the coordinate the peer is asked at, for the reason
    /// [`Self::stream_served_by_peer`] takes one: it is not always this one. Family B's four routed
    /// unaries are `session_agents.SessionAgentService`' since `#unbundle` node 7, and a forward
    /// addressed to the coordinate the caller happened to reach would be answered by a service that
    /// no longer declares the method.
    ///
    /// Called **before** the session is looked up, and before the caller is authenticated: a relay
    /// holds neither the session nor, necessarily, an answer about its caller, and the daemon that
    /// serves the call checks the token itself. A split session's roster and files live on the
    /// daemon holding the codebase while the agent's tools address the daemon running its loop, so
    /// resolved out of this daemon's own sessions the session does not exist at all — the in-jail
    /// roster stays empty, every subagent call is refused, and the main agent is told it has no such
    /// tool (PRD AC12, AC28).
    fn rpc_served_by_peer<Req, Resp>(
        &self,
        service: &'static str,
        rpc_name: &str,
        requested_daemon: &str,
        req: &Req,
    ) -> impl Future<Output = Result<Option<Resp>, Status>> + Send
    where
        Req: Message,
        Resp: Message + Default;

    /// [`Self::rpc_served_by_peer`] for a **server-streaming** RPC: the peer's frames are relayed
    /// one by one, and a stream that stops without its end-of-stream marker terminates as an error
    /// rather than as a short roster the caller would take for the whole one.
    ///
    /// `service` is the coordinate the peer is asked at, which is not always this one: the three
    /// context reads are `session_files.SessionFilesService`' since `#unbundle` node 6, and a
    /// forward addressed to the coordinate the caller happened to reach would be answered by a
    /// service that no longer declares the method.
    fn stream_served_by_peer<Req, Frame>(
        &self,
        service: &'static str,
        rpc_name: &str,
        requested_daemon: &str,
        req: &Req,
    ) -> impl Future<Output = Result<Option<PeerFrames<Frame>>, Status>> + Send
    where
        Req: Message,
        Frame: Message + Default + Send + 'static;
}

impl PeerForwarding for PeerRouting {
    async fn rpc_served_by_peer<Req, Resp>(
        &self,
        service: &'static str,
        rpc_name: &str,
        requested_daemon: &str,
        req: &Req,
    ) -> Result<Option<Resp>, Status>
    where
        Req: Message,
        Resp: Message + Default,
    {
        let PeerRoute::Forward { peer_instance_id } =
            self.classify_addressed_daemon_route(rpc_name, requested_daemon)?
        else {
            return Ok(None);
        };
        log::info!("{rpc_name}: forwarding RPC to remote daemon_instance_id={peer_instance_id}");
        let room = self.common_room_slot(rpc_name)?;
        let answered = room
            .forward_to_peer(&peer_instance_id, service, rpc_name, req.encode_to_vec())
            .await?;
        Resp::decode(answered.as_slice())
            .map(Some)
            .map_err(|e| Status::internal(format!("decode {rpc_name} response from peer: {e}")))
    }

    async fn stream_served_by_peer<Req, Frame>(
        &self,
        service: &'static str,
        rpc_name: &str,
        requested_daemon: &str,
        req: &Req,
    ) -> Result<Option<PeerFrames<Frame>>, Status>
    where
        Req: Message,
        Frame: Message + Default + Send + 'static,
    {
        let PeerRoute::Forward { peer_instance_id } =
            self.classify_addressed_daemon_route(rpc_name, requested_daemon)?
        else {
            return Ok(None);
        };
        log::info!("{rpc_name}: forwarding stream to remote daemon_instance_id={peer_instance_id}");
        let room = self.common_room_slot(rpc_name)?;
        let decoding = rpc_name.to_string();
        room.forward_server_stream_to_peer(
            &peer_instance_id,
            service,
            rpc_name,
            req.encode_to_vec(),
            move |bytes| {
                Frame::decode(bytes.as_slice()).map_err(|e| {
                    Status::internal(format!("decode {decoding} frame from peer: {e}"))
                })
            },
        )
        .await
        .map(Some)
    }
}
