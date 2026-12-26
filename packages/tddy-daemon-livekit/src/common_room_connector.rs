//! Which transport a daemon joins its common room through, chosen once when the runtime is built.
//!
//! [`CommonRoomConnector`] already lets the supervisor's lifecycle run without a LiveKit server.
//! What it did not let anyone choose was the connector itself: the runtime built a
//! [`DaemonCommonRoomConnector`] by name. [`CommonRoomConnectorFactory`] is that choice, handed the
//! parts the runtime assembled (its config, its RPC roster and its peer-discovery handles), so a
//! daemon built by the real `runtime::build` can join an in-memory room in a suite and LiveKit
//! everywhere else. [`LiveKitCommonRoomConnectors`] is the production answer.

use std::sync::Arc;

use tddy_daemon_kernel::config::DaemonConfig;

use crate::common_room_supervisor::{
    CommonRoomConnector, DaemonCommonRoomConnector, PeerDiscoveryHandles,
};
use crate::connection_counters::OpenRooms;

/// What the runtime assembled for its common-room connection.
pub struct CommonRoomParts {
    /// Everything but the LiveKit block, which the target carries.
    pub config: DaemonConfig,
    /// The RPC roster served on the room under `daemon-{instance}`.
    pub entries: Vec<tddy_rpc::ServiceEntry>,
    /// Peer discovery's handles, `None` when this daemon assembled none.
    pub peer_discovery: Option<PeerDiscoveryHandles>,
    /// The daemon's metrics, when the runtime built a registry.
    pub metrics: Option<Arc<dyn crate::metrics_api::MetricsRecorder>>,
    /// The daemon's one open-rooms counter.
    pub open_rooms: Arc<OpenRooms>,
}

/// Builds the connector a daemon's common-room supervisor joins through.
pub trait CommonRoomConnectorFactory: Send + Sync + 'static {
    fn connector(&self, parts: CommonRoomParts) -> Arc<dyn CommonRoomConnector>;
}

/// Joins over LiveKit: the [`DaemonCommonRoomConnector`] every deployed daemon runs.
pub struct LiveKitCommonRoomConnectors;

impl CommonRoomConnectorFactory for LiveKitCommonRoomConnectors {
    fn connector(&self, parts: CommonRoomParts) -> Arc<dyn CommonRoomConnector> {
        Arc::new(DaemonCommonRoomConnector::new(
            parts.config,
            parts.entries,
            parts.peer_discovery,
            parts.metrics,
            parts.open_rooms,
        ))
    }
}
