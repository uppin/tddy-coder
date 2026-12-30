//! Peer routing lives in [`tddy_host_service_api::api::peer_routing`], which routes for every daemon and
//! names no LiveKit crate. What this crate adds is building one from the common-room handles its
//! discovery loop produces.

use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;
use tddy_daemon_kernel_config::DaemonConfig;
pub use tddy_host_service_api::api::peer_routing::PeerRouting;

use crate::livekit_peer_discovery::LiveKitDiscoveryHandles;
use crate::LiveKitPeerForwarder;

use std::sync::Arc;

/// Routing over the common room `discovery` describes, or [`PeerRouting::local_only`] when there is
/// none: no discovery means this machine is the only host.
///
/// The forwarder is built here, where both the plugin and the routing are in scope: the routing
/// takes the built room and names no transport itself.
#[must_use]
pub fn peer_routing_over(
    config: &DaemonConfig,
    discovery: Option<LiveKitDiscoveryHandles>,
) -> PeerRouting {
    peer_routing_over_with(config, discovery, None)
}

/// [`peer_routing_over`], with the codebase-connection watcher the forwarder reports every peer
/// call's outcome to (`Some` on a daemon that watches split sessions' codebase hosts).
#[must_use]
pub fn peer_routing_over_with(
    config: &DaemonConfig,
    discovery: Option<LiveKitDiscoveryHandles>,
    codebase_connections: Option<
        Arc<dyn tddy_session_activity_api::api::codebase_host_reports::CodebaseHostReports>,
    >,
) -> PeerRouting {
    match discovery {
        Some(handles) => PeerRouting::new(
            config.clone(),
            handles.eligible_daemon_source,
            Some(CommonRoom::new(
                LiveKitPeerForwarder::new(handles.common_room_livekit_room)
                    .with_codebase_watcher_wired(codebase_connections),
                config,
            )),
        ),
        None => PeerRouting::local_only(config),
    }
}
