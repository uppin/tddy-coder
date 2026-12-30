//! The LiveKit side of a screen-sharing bridge: joins the room as the one participant that serves
//! the bridge's RPC service and publishes its video track.

use std::sync::Arc;

use livekit::prelude::LocalParticipant;
use livekit::webrtc::prelude::ContinualGatheringPolicy;
use tddy_rpc::RpcService;
use tddy_screenshare_api::api::ServingRooms;

use crate::participant::LiveKitParticipant;
use crate::room_options::tddy_room_options;

/// Joins LiveKit rooms for screen-sharing bridges.
pub struct LiveKitServingRooms;

#[async_trait::async_trait]
impl ServingRooms for LiveKitServingRooms {
    async fn join_serving(
        &self,
        url: &str,
        token: &str,
        service: Arc<dyn RpcService>,
    ) -> anyhow::Result<LocalParticipant> {
        let participant = LiveKitParticipant::connect(
            url,
            token,
            service,
            tddy_room_options(ContinualGatheringPolicy::GatherOnce),
            None,
            None,
        )
        .await?;
        let local = participant.room().local_participant().clone();
        // Drive the RPC event loop in the background; the task holds the room open.
        tokio::spawn(async move { participant.run().await });
        Ok(local)
    }
}
