//! A daemon's common-room connection over the hub, for a daemon built by the real
//! `runtime::build`.
//!
//! [`HubCommonRoomConnectors`] is what a suite hands `RuntimeOptions::with_common_room_connector`:
//! the daemon then joins a hub room the way the LiveKit connector joins a real one — its discovery
//! participant under the bare instance id publishing its advertisement, and its RPC participant
//! under `daemon-{instance}` serving the roster — with the registry its key directory reads kept
//! synced with the room.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel::peer_forwarding::daemon_rpc_identity;
use tddy_daemon_livekit::common_room_connector::{CommonRoomConnectorFactory, CommonRoomParts};
use tddy_daemon_livekit::common_room_supervisor::{
    cloned_entries, CommonRoomConnector, CommonRoomTarget, ConnectedCommonRoom,
    PeerDiscoveryHandles,
};
use tddy_rpc::MultiRpcService;

use super::{HubParticipant, RoomHub};

/// Connectors that join the hub instead of LiveKit. Clone the hub to share it with the suite.
pub struct HubCommonRoomConnectors {
    hub: RoomHub,
}

impl HubCommonRoomConnectors {
    pub fn new(hub: RoomHub) -> Arc<Self> {
        Arc::new(Self { hub })
    }
}

impl CommonRoomConnectorFactory for HubCommonRoomConnectors {
    fn connector(&self, parts: CommonRoomParts) -> Arc<dyn CommonRoomConnector> {
        Arc::new(HubCommonRoomConnector {
            hub: self.hub.clone(),
            config: parts.config,
            entries: parts.entries,
            peer_discovery: parts.peer_discovery,
        })
    }
}

struct HubCommonRoomConnector {
    hub: RoomHub,
    config: DaemonConfig,
    entries: Vec<tddy_rpc::ServiceEntry>,
    peer_discovery: Option<PeerDiscoveryHandles>,
}

#[async_trait]
impl CommonRoomConnector for HubCommonRoomConnector {
    async fn connect(&self, target: CommonRoomTarget) -> Box<dyn ConnectedCommonRoom> {
        let room = target.room().to_string();
        let local_id = local_instance_id_for_config(&self.config);
        let mut participants = Vec::new();
        let mut registry_sync = None;
        if let Some(discovery) = &self.peer_discovery {
            // The room as it is now, before this daemon announces itself: a peer that sees this
            // daemon's advertisement can count on this daemon already knowing the peer's key.
            discovery
                .registry
                .sync_from_participant_fields(self.hub.participants(&room), &local_id);
            registry_sync = Some(self.hub.attach_registry(
                &room,
                &local_id,
                Arc::clone(&discovery.registry),
            ));
            participants.push(self.hub.advertise_daemon(
                &room,
                &self.config,
                &discovery.signing_key,
            ));
        }
        let rpc = self.hub.join(&room, &daemon_rpc_identity(&local_id), "");
        rpc.serve(Arc::new(MultiRpcService::new(cloned_entries(
            &self.entries,
        ))));
        participants.push(rpc);
        Box::new(HubConnectedCommonRoom {
            participants,
            registry_sync,
        })
    }
}

struct HubConnectedCommonRoom {
    participants: Vec<HubParticipant>,
    registry_sync: Option<tokio::task::JoinHandle<()>>,
}

#[async_trait]
impl ConnectedCommonRoom for HubConnectedCommonRoom {
    async fn disconnect(self: Box<Self>) {
        if let Some(sync) = self.registry_sync {
            sync.abort();
        }
        for participant in self.participants {
            participant.leave();
        }
    }
}
