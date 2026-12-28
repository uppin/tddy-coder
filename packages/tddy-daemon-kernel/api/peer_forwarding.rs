//! Serving one daemon's RPC on another daemon, through a [`PeerForwarder`] over the common room.
//!
//! Every multi-host RPC in this system is addressed by a `daemon_instance_id`, and the daemon that
//! takes the call is very often not the one that can answer it: a host's tooling probe, the prompts
//! it raises and the keys it can be given are all facts about **one machine**, and answering them
//! locally would hand the caller this daemon's own answer wearing another host's name.
//!
//! This module is the two halves of that: [`classify_peer_route`] decides whether a call is ours,
//! and [`CommonRoom::forward_to_peer`] / [`CommonRoom::forward_server_stream_to_peer`] carry it to
//! the daemon it belongs to. They live in the kernel because the *subsystems* that route — hosts today, more later — are
//! leaving the daemon crate, while the common-room connection they route over stays in it.
//!
//! `livekit_peer_discovery` re-exports every name here, so no caller in the daemon changed.

use std::sync::Arc;
use std::time::Duration;

use tddy_daemon_extensions::PeerForwarder;
use tddy_daemon_kernel_config::DaemonConfig;

use crate::api::stream_relay::RelayFailure;

/// Whether an RPC should run locally or be forwarded to a discovered peer.
///
/// Previously named `StartSessionPeerRoute`; renamed to `PeerRoute` to reflect that this
/// routing logic is now applied to all eligible RPCs (StartSession, ExecuteTool, ListExecTools, …).
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PeerRoute {
    Local,
    Forward { peer_instance_id: String },
}

/// Decide routing from the requested `daemon_instance_id`, local id, and currently eligible peer ids.
///
/// Generic rename of `classify_start_session_peer_route`; the latter is now a thin wrapper.
pub fn classify_peer_route(
    local_instance_id: &str,
    requested_instance_id: &str,
    eligible_instance_ids: &[String],
) -> Result<PeerRoute, String> {
    let req = requested_instance_id.trim();
    if req.is_empty() {
        log::debug!(
            "classify_peer_route: empty requested id → Local (local_instance_id={})",
            local_instance_id
        );
        return Ok(PeerRoute::Local);
    }
    let local = local_instance_id.trim();
    if req == local {
        log::debug!("classify_peer_route: requested matches local → Local");
        return Ok(PeerRoute::Local);
    }
    if eligible_instance_ids.iter().any(|id| id.trim() == req) {
        log::info!(
            "classify_peer_route: forwarding RPC to peer instance_id={}",
            req
        );
        return Ok(PeerRoute::Forward {
            peer_instance_id: req.to_string(),
        });
    }
    Err(format!(
        "unknown or not connected daemon_instance_id {:?}: peer is not in the current eligible daemon list (configure livekit.common_room and ensure the peer is in the same LiveKit room)",
        req
    ))
}

/// The LiveKit identity a daemon **serves** its RPC services on: a fixed `daemon-` prefix over the
/// instance id, matching what `main.rs` joins the common room with.
///
/// A daemon is present in the common room twice: a *discovery* participant under the bare instance
/// id, which publishes the advertisement and runs no RPC server, and this *RPC* participant. The
/// eligible-daemon list is built from the discovery identity, so every routing decision yields a
/// bare id that has to be mapped here before a request is published — addressing the bare id
/// reaches a participant that never answers.
///
/// See `docs/ft/web/daemon-selector-livekit-rpc.md` § The daemon identity subtlety.
pub fn daemon_rpc_identity(instance_id: &str) -> String {
    // Composed from the constant `token.TokenService` refuses to mint, so no client can ever be
    // admitted under a name that lands here.
    format!(
        "{}{}",
        tddy_service_interface::RESERVED_DAEMON_IDENTITY_PREFIX,
        instance_id.trim()
    )
}

/// The name of the room that belongs to the checkout owned by `session_id`: `session-{session_id}`.
///
/// Both the daemon holding the worktree and the daemon running the agent derive this from an id they
/// already exchange, so the room name never has to travel as a field of its own — and the two can
/// never disagree about it.
pub fn session_room_name(session_id: &str) -> String {
    format!("session-{session_id}")
}

/// Default deadline for one forwarded unary RPC, and for opening a forwarded server stream; the
/// value `DaemonConfig::peer_forward_timeout_secs` takes when the operator sets nothing. Forwarders
/// read the configured deadline from their [`CommonRoom`], never this constant.
///
/// A LiveKit data-channel call has no transport-level timeout: if the peer's RPC participant is
/// gone (or never answers), the pending call is simply never resolved and the caller waits
/// forever — the operator sees an action that neither completes nor fails. Generous enough for a
/// forward carrying a whole attachment's bytes over chunked data frames, short enough that a dead
/// peer surfaces as an error rather than a hang.
///
/// Derived from the config library's default (`default_peer_forward_timeout_secs`), so the YAML
/// default and this constant cannot drift apart.
pub const PEER_FORWARD_TIMEOUT: Duration =
    Duration::from_secs(tddy_daemon_kernel_config::default_peer_forward_timeout_secs());

/// How long a forwarded server stream may go without a frame before it is terminated as an error.
///
/// A stream that stops producing must never look like a stream that ended: the consumer would
/// write a truncated document as if it were whole (see `docs/ft/coder/rpc-multi-transport.md` —
/// a single lost chunk frame wedges a call with no error).
/// Also bounded from below, by `tddy_tools::session_agents::PASS_LONG_ENOUGH_TO_BE_SERVICE`: a
/// subscriber classifies a roster pass by how long it lasted, so tearing a forwarded stream down
/// faster than that threshold would make every relay-idle teardown read as churn and park a
/// cross-host roster at its reconnect ceiling. `tddy-tools` is only a dev-dependency here, so that
/// relation is pinned by a test rather than a `const` assert — see
/// `tests/session_agent_roster_acceptance.rs`.
pub const PEER_FORWARD_STREAM_IDLE_TIMEOUT: Duration = Duration::from_secs(30);

/// The common room as every forwarding call sees it: the transport that carries a call to a peer
/// **and** how long a forward may wait. The deadline rides with the transport because it is the one
/// thing every forwarding call site already holds, so the setting reaches all of them without a
/// global (the e2e tests run several daemons in one process) and without a new argument on each.
#[derive(Clone)]
pub struct CommonRoom {
    forwarder: Arc<dyn PeerForwarder>,
    forward_timeout: Duration,
}

impl CommonRoom {
    /// A common room whose forwards travel through `forwarder`, with the deadline `config` names.
    pub fn new(forwarder: Arc<dyn PeerForwarder>, config: &DaemonConfig) -> Self {
        Self {
            forwarder,
            forward_timeout: config.peer_forward_timeout(),
        }
    }

    /// Whether a peer can be reached at all right now.
    pub async fn is_connected(&self) -> bool {
        self.forwarder.is_connected().await
    }

    /// How long a forward to a peer waits for its answer.
    pub fn forward_timeout(&self) -> Duration {
        self.forward_timeout
    }

    /// Forward a generic RPC to a peer daemon in the common room, through the [`PeerForwarder`].
    ///
    /// This is the generic building block for all peer-forwarding. It:
    /// 1. Hands the call to the [`PeerForwarder`], which addresses the peer's
    ///    [`daemon_rpc_identity`] (`failed_precondition` if no transport is connected).
    /// 2. Calls `{service}/{method}` with the given `body` bytes, bounded by
    ///    [`CommonRoom::forward_timeout`].
    pub async fn forward_to_peer(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
    ) -> Result<Vec<u8>, tddy_rpc::Status> {
        self.forward_to_peer_within(peer_id, service, method, body, self.forward_timeout)
            .await
    }

    /// [`CommonRoom::forward_to_peer`] with an explicit deadline, for the few calls whose peer-side
    /// work is bounded by something other than a round trip.
    ///
    /// The configured forward deadline is sized for a peer that answers promptly or not at all. A
    /// call the peer spends minutes serving — cloning a repository, cutting a worktree — needs a
    /// deadline drawn from *that* budget instead, or the caller gives up while the peer is still
    /// building and both sides end up believing something different about what exists.
    pub async fn forward_to_peer_within(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
        deadline: Duration,
    ) -> Result<Vec<u8>, tddy_rpc::Status> {
        match tokio::time::timeout(
            deadline,
            self.forwarder.call_unary(peer_id, service, method, body),
        )
        .await
        {
            Err(_) => {
                let status = peer_forward_deadline_status(service, method, peer_id, deadline);
                self.forwarder.on_deadline_elapsed(peer_id, &status);
                Err(status)
            }
            Ok(result) => result,
        }
    }

    /// Forward a **server-streaming** RPC to a peer daemon, relaying each frame decoded by
    /// `decode_frame` into the returned receiver.
    ///
    /// The transport already does the streaming ([`PeerForwarder::call_server_stream`]); what a
    /// daemon needs on top is a deadline, and the guarantee that a stream which stops without its end-of-stream marker terminates **as an
    /// error** rather than as a short but successful stream. That distinction is the whole point: a
    /// caller writing frames to disk cannot tell a truncated document from a complete one.
    ///
    /// Opening the stream waits [`CommonRoom::forward_timeout`]; the per-frame idle timeout is the
    /// fixed [`PEER_FORWARD_STREAM_IDLE_TIMEOUT`].
    pub async fn forward_server_stream_to_peer<T, D>(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
        decode_frame: D,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<T, tddy_rpc::Status>>, tddy_rpc::Status>
    where
        T: Send + 'static,
        D: Fn(Vec<u8>) -> Result<T, tddy_rpc::Status> + Send + 'static,
    {
        self.open_relayed_stream(
            peer_id,
            service,
            method,
            body,
            self.forward_timeout,
            decode_frame,
            RelayFailure::into_status,
        )
        .await
        .map_err(RelayFailure::into_status)
    }

    /// [`CommonRoom::forward_server_stream_to_peer`] for a caller that must tell the peer's own answer
    /// from its silence.
    ///
    /// Opening the stream and every frame after it are bounded by [`PEER_FORWARD_STREAM_IDLE_TIMEOUT`]
    /// alone: a forwarded start is paced by its peer's keep-alives, not by a deadline on the whole
    /// call. Each failure says which of the two it was (see [`RelayFailure`]).
    pub(crate) async fn forward_server_stream_classified<T, D>(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
        decode_frame: D,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<T, RelayFailure>>, RelayFailure>
    where
        T: Send + 'static,
        D: Fn(Vec<u8>) -> Result<T, tddy_rpc::Status> + Send + 'static,
    {
        self.open_relayed_stream(
            peer_id,
            service,
            method,
            body,
            PEER_FORWARD_STREAM_IDLE_TIMEOUT,
            decode_frame,
            std::convert::identity,
        )
        .await
    }

    /// Open a server stream within `open_deadline` and relay its frames, passing each terminal failure
    /// through `classify`. An open that never answers is silence; a transport refusal is the peer's.
    #[allow(clippy::too_many_arguments)]
    async fn open_relayed_stream<T, E, D, C>(
        &self,
        peer_id: &str,
        service: &str,
        method: &str,
        body: Vec<u8>,
        open_deadline: Duration,
        decode_frame: D,
        classify: C,
    ) -> Result<tokio::sync::mpsc::UnboundedReceiver<Result<T, E>>, RelayFailure>
    where
        T: Send + 'static,
        E: Send + 'static,
        D: Fn(Vec<u8>) -> Result<T, tddy_rpc::Status> + Send + 'static,
        C: Fn(RelayFailure) -> E + Send + 'static,
    {
        let frames = match tokio::time::timeout(
            open_deadline,
            self.forwarder
                .call_server_stream(peer_id, service, method, body),
        )
        .await
        {
            Err(_) => {
                let status = peer_forward_deadline_status(service, method, peer_id, open_deadline);
                self.forwarder.on_deadline_elapsed(peer_id, &status);
                return Err(RelayFailure::Silent(status));
            }
            Ok(Err(status)) => return Err(RelayFailure::Peer(status)),
            Ok(Ok(frames)) => frames,
        };

        // Deliberately unbounded: the transport sits behind the port and may be filled by a
        // **shared** response loop, so a relay that stopped draining the receiver it hands back
        // could block response dispatch for every other in-flight call on the same connection —
        // head-of-line blocking across unrelated RPCs, which is worse than buffering one stream.
        // This relay therefore always drains the forwarder's receiver and buffers here. What bounds
        // the buffer instead is the payload: both callers cap what they accept
        // (`max_attachment_bytes` re-checked while accumulating in
        // `fetch_peer_staged_attachment`, the same cap checked before the first frame in
        // `stream_read_host_document`), and both relayed streams are short-lived. Bounding this
        // safely needs backpressure the transport can express without stalling its shared loop.
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        let peer_id = peer_id.to_string();
        let service = service.to_string();
        let method = method.to_string();
        tokio::spawn(async move {
            crate::api::stream_relay::Relay {
                idle_timeout: PEER_FORWARD_STREAM_IDLE_TIMEOUT,
                decode_frame,
                idle_status: || {
                    peer_forward_deadline_status(
                        &service,
                        &method,
                        &peer_id,
                        PEER_FORWARD_STREAM_IDLE_TIMEOUT,
                    )
                },
            }
            .run(frames, tx, classify)
            .await;
        });
        Ok(rx)
    }
}

fn peer_forward_deadline_status(
    service: &str,
    method: &str,
    peer_id: &str,
    waited: Duration,
) -> tddy_rpc::Status {
    tddy_rpc::Status::deadline_exceeded(format!(
        "forwarding {service}/{method} to daemon {peer_id}: no answer within {} s",
        waited.as_secs()
    ))
}

#[cfg(test)]
mod common_room_tests {
    use super::*;
    use tddy_daemon_kernel_config::DaemonConfig;

    #[test]
    fn a_sessions_room_is_named_after_the_session() {
        assert_eq!(
            session_room_name("1780828020298-abc"),
            "session-1780828020298-abc"
        );
    }

    #[test]
    fn a_common_room_carries_the_deadline_the_config_names() {
        let config = DaemonConfig {
            peer_forward_timeout_secs: 7,
            ..Default::default()
        };

        let room = CommonRoom::new(Arc::new(tddy_daemon_extensions::NoPeerForwarding), &config);

        assert_eq!(room.forward_timeout(), Duration::from_secs(7));
    }
}

#[cfg(test)]
mod daemon_rpc_identity_tests {
    use super::*;

    #[test]
    fn addresses_a_daemons_rpc_participant_with_the_prefix_the_mint_refuses() {
        // Given the identity a daemon actually serves RPC on
        let identity = daemon_rpc_identity("udoo");

        // When compared against the prefix `token.TokenService` refuses to mint

        // Then they are the same convention — if this drifts, the mint starts refusing the wrong
        // names and admitting the right ones
        assert!(
            identity.starts_with(tddy_service_interface::RESERVED_DAEMON_IDENTITY_PREFIX),
            "expected {identity} to carry {}",
            tddy_service_interface::RESERVED_DAEMON_IDENTITY_PREFIX
        );
    }
}
