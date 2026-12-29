use crate::livekit_peer_discovery::advertisement::{
    sandboxed_codebase_support, AdvertisedSigningKey, DaemonAdvertisement,
};
use crate::livekit_peer_discovery::metadata_publish::advance_daemon_adv_publish_on_tick;
use crate::livekit_peer_discovery::metadata_publish::connect_common_room_publish_metadata;
use crate::livekit_peer_discovery::metadata_publish::livekit_common_room_connect_strings;
use crate::livekit_peer_discovery::metadata_publish::DaemonAdvPublishState;
use crate::livekit_peer_discovery::peer_registry::CommonRoomPeerRegistry;
use crate::metrics_api::{JoinResult, LiveKitRoomKind, MetricsRecorder, ReconnectPhase};
use crate::session_reach::livekit_integration_state;
use livekit::prelude::{ConnectionState, Room, RoomEvent};
use livekit::DisconnectReason;
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tddy_daemon_extensions::{IntegrationReporter, IntegrationState};
use tddy_daemon_kernel_api::api::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};
use tddy_daemon_kernel_config::{DaemonConfig, LiveKitConfig};

use crate::livekit_peer_discovery::SET_METADATA_AFTER_CONNECTED_SETTLE_MS;
use crate::livekit_peer_discovery::SET_METADATA_RETRY_INTERVAL_SECS;

/// The discovery loop alone: join the common room, publish this daemon's advertisement, keep
/// `registry` and `room_slot` in sync, and reconnect for ever when the room drops it.
///
/// Returned as a handle because it never ends on its own: the only way to stop discovering peers in
/// a room is for its owner to abort it, which is what a reconfigured common room does.
///
/// Reports on `status`: what the configuration says while the first attempt is made (`Connecting`
/// for a complete `livekit:` block, otherwise `Disabled` / `Misconfigured`), `Connected` once the
/// room is joined, and `Unreachable` with the reason whenever a connect fails or the room is lost.
/// Retries do not report `Connecting` again, so `Unreachable` keeps the moment it began.
pub fn spawn_common_room_discovery_loop(
    config: Arc<DaemonConfig>,
    registry: Arc<CommonRoomPeerRegistry>,
    room_slot: Arc<tokio::sync::RwLock<Option<Arc<Room>>>>,
    signing_key: AdvertisedSigningKey,
    status: IntegrationReporter,
    codebase_connections: Option<
        Arc<dyn tddy_session_activity_api::api::codebase_host_reports::CodebaseHostReports>,
    >,
    metrics: Option<Arc<dyn MetricsRecorder>>,
) -> tokio::task::JoinHandle<()> {
    tokio::spawn(async move {
        status.report(livekit_integration_state(config.livekit.as_ref()));
        loop {
            let local_id = local_instance_id_for_config(&config);
            let outcome = common_room_discovery_cycle(
                config.clone(),
                registry.clone(),
                room_slot.clone(),
                signing_key.clone(),
                &status,
                codebase_connections.clone(),
                metrics.clone(),
            )
            .await;
            status.report(match &outcome {
                Ok(reason) => common_room_lost_state(*reason),
                Err(e) => common_room_failure_state(config.livekit.as_ref(), e),
            });
            let retry_secs: u64 = match &outcome {
                Ok(Some(DisconnectReason::DuplicateIdentity)) => 6,
                _ => 2,
            };
            if let Err(e) = &outcome {
                log::warn!(
                    "common_room_discovery_cycle ended: {e:#} — clearing room handle; retry in {}s (local_livekit_identity={})",
                    retry_secs,
                    local_id
                );
            }
            {
                let mut g = room_slot.write().await;
                *g = None;
            }
            registry.clear();
            tokio::time::sleep(Duration::from_secs(retry_secs)).await;
        }
    })
}

/// Runs the periodic + event-driven registry sync until the room disconnects or the event channel ends.
///
/// Returns `Some(reason)` after `RoomEvent::Disconnected`, or `None` when the event channel
/// ends. Always calls `Room::close` so the next discovery cycle starts from a clean engine state.
#[allow(clippy::too_many_arguments)] // room/event/registry wiring; a struct would obscure call sites
async fn run_common_room_registry_loop(
    room: Arc<Room>,
    mut events: tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    mut event_buffer: VecDeque<RoomEvent>,
    registry: Arc<CommonRoomPeerRegistry>,
    room_name: String,
    local_id: String,
    daemon_adv_metadata: String,
    set_metadata_budget: Duration,
    codebase_connections: Option<
        Arc<dyn tddy_session_activity_api::api::codebase_host_reports::CodebaseHostReports>,
    >,
    metrics: Option<Arc<dyn MetricsRecorder>>,
) -> Option<DisconnectReason> {
    let visible = registry.sync_from_room(room.as_ref(), &local_id);
    if let Some(watcher) = &codebase_connections {
        watcher.peers_visible(&visible, tddy_daemon_kernel_api::api::now_unix_ms());
    }

    tokio::time::sleep(Duration::from_millis(
        SET_METADATA_AFTER_CONNECTED_SETTLE_MS,
    ))
    .await;

    let mut publish_st = DaemonAdvPublishState {
        on_server: room.local_participant().metadata() == daemon_adv_metadata,
        round_deadline: None,
        last_sdk_call: None,
        sdk_attempt: 0,
    };
    if publish_st.on_server {
        log::info!(
            "common_room_discovery: daemon advertisement already in local participant metadata for instance_id={}",
            local_id
        );
    } else {
        publish_st.round_deadline = Some(Instant::now() + set_metadata_budget);
        log::debug!(
            "common_room_discovery: set_metadata publish round started budget_ms={}",
            set_metadata_budget.as_millis()
        );
    }

    let mut meta_tick =
        tokio::time::interval(Duration::from_secs(SET_METADATA_RETRY_INTERVAL_SECS));
    meta_tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    meta_tick.tick().await;

    // 500 ms: safety net if participant events are delayed or missed; see module docs.
    let mut tick = crate::sync_tick::sync_tick();
    loop {
        tokio::select! {
            _ = async {
                tick.tick().await;
                let visible = registry.sync_from_room(room.as_ref(), &local_id);
                if let Some(watcher) = &codebase_connections {
                    watcher.peers_visible(&visible, tddy_daemon_kernel_api::api::now_unix_ms());
                    watcher.settle_due(tddy_daemon_kernel_api::api::now_unix_ms());
                }
                advance_daemon_adv_publish_on_tick(
                    room.as_ref(),
                    &local_id,
                    &daemon_adv_metadata,
                    set_metadata_budget,
                    &mut publish_st,
                    metrics.as_deref(),
                )
                .await;
            } => {}
            _ = meta_tick.tick(), if !publish_st.on_server => {
                publish_st.round_deadline = Some(Instant::now() + set_metadata_budget);
                publish_st.last_sdk_call = None;
                log::debug!(
                    "common_room_discovery: set_metadata scheduled retry round budget_ms={}",
                    set_metadata_budget.as_millis()
                );
            }
            ev = async {
                if let Some(e) = event_buffer.pop_front() {
                    Some(e)
                } else {
                    events.recv().await
                }
            } => {
                let Some(ev) = ev else {
                    log::warn!(
                        "common_room_discovery: LiveKit disconnected room={} identity={} (event channel closed)",
                        room_name,
                        local_id
                    );
                    let _ = room.close().await;
                    return None;
                };
                match ev {
                    RoomEvent::Connected {
                        participants_with_tracks,
                    } => {
                        log::info!(
                            "common_room_discovery: LiveKit session active room={} identity={} remote_participants_with_tracks={}",
                            room_name,
                            local_id,
                            participants_with_tracks.len()
                        );
                    }
                    RoomEvent::Reconnecting => {
                        log::info!(
                            "common_room_discovery: LiveKit reconnecting room={} identity={}",
                            room_name,
                            local_id
                        );
                        if let Some(metrics) = &metrics {
                            metrics.livekit_reconnect(
                                LiveKitRoomKind::Common,
                                ReconnectPhase::Reconnecting,
                            );
                        }
                    }
                    RoomEvent::Reconnected => {
                        log::info!(
                            "common_room_discovery: LiveKit reconnected room={} identity={}",
                            room_name,
                            local_id
                        );
                        if let Some(metrics) = &metrics {
                            metrics.livekit_reconnect(
                                LiveKitRoomKind::Common,
                                ReconnectPhase::Reconnected,
                            );
                        }
                        publish_st.on_server = false;
                        publish_st.round_deadline = Some(Instant::now() + set_metadata_budget);
                        publish_st.last_sdk_call = None;
                        publish_st.sdk_attempt = 0;
                    }
                    RoomEvent::ParticipantConnected(p) => {
                        log::info!(
                            "common_room_discovery: ParticipantConnected identity={:?}",
                            p.identity()
                        );
                        let visible = registry.sync_from_room(room.as_ref(), &local_id);
                        if let Some(watcher) = &codebase_connections {
                            watcher.peers_visible(&visible, tddy_daemon_kernel_api::api::now_unix_ms());
                        }
                    }
                    RoomEvent::ParticipantDisconnected(p) => {
                        log::info!(
                            "common_room_discovery: ParticipantDisconnected identity={:?} reason={:?}",
                            p.identity(),
                            p.disconnect_reason()
                        );
                        let visible = registry.sync_from_room(room.as_ref(), &local_id);
                        if let Some(watcher) = &codebase_connections {
                            watcher.peers_visible(&visible, tddy_daemon_kernel_api::api::now_unix_ms());
                        }
                    }
                    RoomEvent::ConnectionStateChanged(state) => {
                        if state != ConnectionState::Connected {
                            log::info!(
                                "common_room_discovery: LiveKit connection state {:?} room={} identity={}",
                                state,
                                room_name,
                                local_id
                            );
                        }
                    }
                    RoomEvent::Disconnected { reason } => {
                        if reason == DisconnectReason::DuplicateIdentity {
                            log::warn!(
                                "common_room_discovery: LiveKit disconnected room={} identity={} reason=DuplicateIdentity — another client joined livekit.common_room with the same identity; stop the other process or set daemon_instance_id / daemon_instance_id_append_startup_timestamp (see dev.desktop.yaml)",
                                room_name,
                                local_id
                            );
                        } else {
                            log::warn!(
                                "common_room_discovery: LiveKit disconnected room={} identity={} reason={:?}",
                                room_name,
                                local_id,
                                reason
                            );
                        }
                        if let Some(metrics) = &metrics {
                            metrics.livekit_reconnect(
                                LiveKitRoomKind::Common,
                                ReconnectPhase::Disconnected,
                            );
                        }
                        let _ = room.close().await;
                        return Some(reason);
                    }
                    _ => {}
                }
            }
        }
    }
}

/// What a failed discovery cycle means for the status board: the operator's configuration when that
/// is what the cycle could not use (`Disabled`, `Misconfigured`), otherwise a room that did not
/// answer, with the failure.
pub(super) fn common_room_failure_state(
    livekit: Option<&LiveKitConfig>,
    error: &anyhow::Error,
) -> IntegrationState {
    match livekit_integration_state(livekit) {
        IntegrationState::Connecting => IntegrationState::Unreachable {
            error: format!("{error:#}"),
        },
        configuration => configuration,
    }
}

/// What a joined room that ended means for the status board.
pub(super) fn common_room_lost_state(reason: Option<DisconnectReason>) -> IntegrationState {
    let reason = reason.map_or_else(|| "no reason given".to_string(), |r| format!("{r:?}"));
    IntegrationState::Unreachable {
        error: format!("left the common room: {reason}"),
    }
}

async fn common_room_discovery_cycle(
    config: Arc<DaemonConfig>,
    registry: Arc<CommonRoomPeerRegistry>,
    room_slot: Arc<tokio::sync::RwLock<Option<Arc<Room>>>>,
    signing_key: AdvertisedSigningKey,
    status: &IntegrationReporter,
    codebase_connections: Option<
        Arc<dyn tddy_session_activity_api::api::codebase_host_reports::CodebaseHostReports>,
    >,
    metrics: Option<Arc<dyn MetricsRecorder>>,
) -> anyhow::Result<Option<DisconnectReason>> {
    let (room_name, url, api_key, api_secret) = livekit_common_room_connect_strings(&config)?;
    let set_metadata_budget = config.common_room_set_metadata_attempt_budget();
    let local_id = local_instance_id_for_config(&config);
    let gen = tddy_livekit::TokenGenerator::new(
        api_key,
        api_secret,
        room_name.clone(),
        local_id.clone(),
        Duration::from_secs(3600),
    );
    let token = gen
        .generate()
        .map_err(|e| anyhow::anyhow!("LiveKit token: {e}"))?;
    log::info!(
        "common_room_discovery: connecting to LiveKit room={} identity={} url_len={}",
        room_name,
        local_id,
        url.len()
    );
    let repos_base_path = config.repos_base_path_or_default().to_string();
    let host_id = local_base_instance_id_for_config(&config);
    let advertisement = DaemonAdvertisement {
        instance_id: local_id.clone(),
        label: format!("{local_id} (this daemon)"),
        repos_base_path,
        max_attachment_bytes: config.max_attachment_bytes,
        sandboxed_codebase: sandboxed_codebase_support(),
        signing_key_id: signing_key.key_id,
        signing_public_key: signing_key.public_key,
    };
    let (room, events, event_buffer, daemon_adv_metadata) =
        match connect_common_room_publish_metadata(
            &room_name,
            &url,
            &token,
            &advertisement,
            &host_id,
            config
                .livekit
                .as_ref()
                .map(|lk| lk.ice_gathering)
                .unwrap_or_default(),
        )
        .await
        {
            Ok(connected) => {
                if let Some(metrics) = &metrics {
                    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Joined);
                }
                connected
            }
            Err(error) => {
                if let Some(metrics) = &metrics {
                    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Failed);
                }
                return Err(error);
            }
        };
    {
        let mut g = room_slot.write().await;
        *g = Some(room.clone());
    }
    status.report(IntegrationState::Connected);
    log::info!(
        "common_room_discovery: common-room LiveKit session ready for instance_id={} (metadata publish is best-effort)",
        local_id
    );

    let end = run_common_room_registry_loop(
        room,
        events,
        event_buffer,
        registry,
        room_name,
        local_id,
        daemon_adv_metadata,
        set_metadata_budget,
        codebase_connections,
        metrics,
    )
    .await;
    Ok(end)
}
