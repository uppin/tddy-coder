use crate::common_room_supervisor::ConnectedCommonRoom;
use crate::common_room_supervisor::PeerDiscoveryHandles;
use crate::common_room_supervisor::PARTICIPANT_LEAVE_GRACE;
use async_trait::async_trait;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use tokio::task::JoinHandle;

/// This daemon's live presence in a common room: the RPC participant, the discovery loop, and the
/// handles they fill.
pub(super) struct RunningCommonRoom {
    /// `Option`s so `disconnect` can take them while `Drop` still owns the struct.
    pub(super) participant: Option<JoinHandle<()>>,
    pub(super) participant_shutdown: Arc<AtomicBool>,
    pub(super) discovery: Option<JoinHandle<()>>,
    pub(super) peer_discovery: Option<PeerDiscoveryHandles>,
}

/// A running common room that is dropped without `disconnect` — Desktop quitting, the supervisor
/// task aborted — stops its discovery and participant tasks instead of leaving them detached.
impl Drop for RunningCommonRoom {
    fn drop(&mut self) {
        self.participant_shutdown.store(true, Ordering::Relaxed);
        // Discovery reconnects for ever by design, so it is stopped before its room is closed —
        // otherwise it would simply rejoin the room this daemon is leaving.
        if let Some(discovery) = self.discovery.take() {
            discovery.abort();
        }
        if let Some(participant) = self.participant.take() {
            participant.abort();
        }
        let Some(handles) = self.peer_discovery.take() else {
            return;
        };
        // `Drop` cannot await the room slot, so a contended lock leaves the room to its owner;
        // the close itself runs on the current runtime when there is one.
        let Ok(mut room_slot) = handles.room_slot.try_write() else {
            return;
        };
        let Some(room) = room_slot.take() else {
            return;
        };
        drop(room_slot);
        if let Ok(runtime) = tokio::runtime::Handle::try_current() {
            runtime.spawn(async move {
                if let Err(e) = room.close().await {
                    log::warn!(
                        target: "tddy_daemon::common_room",
                        "closing the discovery participant's room: {e}"
                    );
                }
            });
        }
    }
}

#[async_trait]
impl ConnectedCommonRoom for RunningCommonRoom {
    async fn disconnect(mut self: Box<Self>) {
        // Discovery reconnects for ever by design, so it is stopped before its room is closed —
        // otherwise it would simply rejoin the room this daemon is leaving.
        if let Some(discovery) = self.discovery.take() {
            discovery.abort();
        }
        if let Some(handles) = self.peer_discovery.take() {
            let room = handles.room_slot.write().await.take();
            if let Some(room) = room {
                if let Err(e) = room.close().await {
                    log::warn!(
                        target: "tddy_daemon::common_room",
                        "closing the discovery participant's room: {e}"
                    );
                }
            }
            // The peers in the room being left are not the peers in the room being joined.
            handles.registry.clear();
        }

        self.participant_shutdown.store(true, Ordering::Relaxed);
        let Some(mut participant) = self.participant.take() else {
            return;
        };
        if tokio::time::timeout(PARTICIPANT_LEAVE_GRACE, &mut participant)
            .await
            .is_err()
        {
            log::warn!(
                target: "tddy_daemon::common_room",
                "the RPC participant did not leave its room within {PARTICIPANT_LEAVE_GRACE:?} — dropping it"
            );
            participant.abort();
        }
    }
}
