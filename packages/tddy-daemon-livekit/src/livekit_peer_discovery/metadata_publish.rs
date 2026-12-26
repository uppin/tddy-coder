use crate::livekit_peer_discovery::advertisement::{daemon_metadata_json, DaemonAdvertisement};
use crate::livekit_peer_discovery::SET_METADATA_MIN_SDK_CALL_INTERVAL;
use crate::livekit_peer_discovery::SET_METADATA_RETRY_INTERVAL_SECS;
use crate::metrics_api::{LiveKitRoomKind, MetricsRecorder};
use livekit::prelude::{Room, RoomError, RoomEvent};
use std::collections::VecDeque;
use std::sync::Arc;
use std::time::{Duration, Instant};
use tddy_daemon_kernel::config::{DaemonConfig, LiveKitConfig};

/// Validates `livekit` + `common_room` URL/key/secret strings for discovery, returning
/// `(room_name, url, api_key, api_secret)`.
///
/// Also the source of truth for minting a **scoped** join token for a process this daemon spawns
/// into the same room (a split session's agent), so the room it is granted is exactly the room this
/// daemon's peer routing rides.
///
/// `pub` rather than `pub(crate)` because the callers that spawn such a process — `split_session`
/// and the hosted agent clone — stayed in `tddy-daemon` when this module left. Widened as a
/// consequence of the crate boundary, not as a new entry point: this stays the one place the
/// common room's connect strings are validated.
pub fn livekit_common_room_connect_strings(
    config: &DaemonConfig,
) -> anyhow::Result<(String, String, String, String)> {
    let livekit = config
        .livekit
        .as_ref()
        .ok_or_else(|| anyhow::anyhow!("LiveKit not configured"))?;
    // The operator's switch, asked before any field is: a daemon told not to join and a daemon
    // that cannot are different operator problems, and must read differently.
    anyhow::ensure!(
        LiveKitConfig::common_room_enabled(Some(livekit)),
        "the common room is disabled (livekit.enabled is false)"
    );
    let room_name = livekit
        .common_room
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("livekit.common_room not set"))?
        .to_string();
    let url = livekit
        .url
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("livekit.url not set"))?
        .to_string();
    let api_key = livekit
        .api_key
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("livekit.api_key not set"))?
        .to_string();
    let api_secret = livekit
        .api_secret
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .ok_or_else(|| anyhow::anyhow!("livekit.api_secret not set"))?
        .to_string();
    Ok((room_name, url, api_key, api_secret))
}

/// Connects to the common room and waits for [`RoomEvent::Connected`].
///
/// Daemon advertisement metadata is published from [`run_common_room_registry_loop`] (retries on failure).
/// Earlier room events are buffered and replayed into that loop.
pub(super) async fn connect_common_room_publish_metadata(
    room_name: &str,
    url: &str,
    token: &str,
    advertisement: &DaemonAdvertisement,
    host_id: &str,
    ice_gathering: tddy_daemon_kernel::config::IceGathering,
) -> anyhow::Result<(
    Arc<Room>,
    tokio::sync::mpsc::UnboundedReceiver<RoomEvent>,
    VecDeque<RoomEvent>,
    String,
)> {
    tddy_livekit::pin_webrtc_runtime();
    let (room, mut events) = Room::connect(
        url,
        token,
        tddy_livekit::tddy_room_options(crate::ice_gathering_policy(ice_gathering)),
    )
    .await?;
    let room = Arc::new(room);
    let lp = room.local_participant();
    log::info!(
        "common_room_discovery: LiveKit connected room={} identity={} participant_sid={:?} connection_state={:?}",
        room_name,
        advertisement.instance_id,
        lp.sid(),
        room.connection_state()
    );
    let meta_json = daemon_metadata_json(advertisement, host_id)?;
    let meta_len = meta_json.len();

    let mut buffered = VecDeque::new();
    log::info!(
        "common_room_discovery: awaiting RoomEvent::Connected (metadata_len={} will publish in session loop)",
        meta_len
    );
    tokio::time::timeout(Duration::from_secs(30), async {
        loop {
            let ev = events
                .recv()
                .await
                .ok_or_else(|| anyhow::anyhow!("event channel closed before RoomEvent::Connected"))?;
            match ev {
                RoomEvent::Connected {
                    participants_with_tracks,
                } => {
                    log::info!(
                        "common_room_discovery: RoomEvent::Connected remote_participants_with_tracks={}",
                        participants_with_tracks.len()
                    );
                    break;
                }
                other => buffered.push_back(other),
            }
        }
        Ok::<(), anyhow::Error>(())
    })
    .await
    .map_err(|_| anyhow::anyhow!("timeout waiting for RoomEvent::Connected (30s)"))??;

    Ok((room, events, buffered, meta_json))
}

/// One [`LocalParticipant::set_metadata`] call with DEBUG context (SDK **5 s** timeout per call).
async fn set_daemon_advertisement_metadata_once(
    room: &Room,
    phase: &'static str,
    attempt: u32,
    intent: String,
) -> Result<(), RoomError> {
    let lp = room.local_participant();
    let cached_before = lp.metadata();
    log::debug!(
        "common_room_discovery: set_metadata attempt phase={phase} sdk_attempt={} connection_state={:?} participant_sid={:?} intent_len={} cached_len={} cached_eq_intent={}",
        attempt,
        room.connection_state(),
        lp.sid(),
        intent.len(),
        cached_before.len(),
        cached_before == intent,
    );
    let t0 = Instant::now();
    let out = lp.set_metadata(intent.clone()).await;
    let elapsed_ms = t0.elapsed().as_millis();
    let cached_after = room.local_participant().metadata();
    match &out {
        Ok(()) => {
            log::debug!(
                "common_room_discovery: set_metadata ok phase={phase} sdk_attempt={} elapsed_ms={} cached_len_after={}",
                attempt,
                elapsed_ms,
                cached_after.len(),
            );
        }
        Err(e) => {
            let after_matches = cached_after == intent;
            log::debug!(
                "common_room_discovery: set_metadata err phase={phase} sdk_attempt={} elapsed_ms={} err={e:?} cached_len_after={} cached_eq_intent_after_err={}",
                attempt,
                elapsed_ms,
                cached_after.len(),
                after_matches,
            );
            log::debug!(
                "common_room_discovery: set_metadata err hint phase={phase} sdk_attempt={}: {}",
                attempt,
                if after_matches {
                    "local participant cache already matches intent — server likely applied metadata (e.g. via ParticipantUpdate) but RequestResponse did not arrive within the SDK 5s timeout; safe to ignore if peers see the ad"
                } else {
                    "local cache still differs from intent — signaling ack likely missing and state not updated yet"
                },
            );
        }
    }
    out
}

#[derive(Debug)]
pub(super) struct DaemonAdvPublishState {
    pub(super) on_server: bool,
    /// Wall-clock end of the current publish round (`None` when published or between scheduled retries).
    pub(super) round_deadline: Option<Instant>,
    pub(super) last_sdk_call: Option<Instant>,
    pub(super) sdk_attempt: u32,
}

/// One step of daemon-advertisement publish: registry sync is done by the caller.
pub(super) async fn advance_daemon_adv_publish_on_tick(
    room: &Room,
    local_id: &str,
    intent: &str,
    budget: Duration,
    st: &mut DaemonAdvPublishState,
    metrics: Option<&dyn MetricsRecorder>,
) {
    if st.on_server {
        return;
    }
    if room.local_participant().metadata() == intent {
        log::info!(
            "common_room_discovery: published daemon advertisement for instance_id={} (local cache matched intent)",
            local_id
        );
        st.on_server = true;
        st.round_deadline = None;
        return;
    }
    let Some(deadline) = st.round_deadline else {
        return;
    };
    let now = Instant::now();
    if now >= deadline {
        log::warn!(
            "common_room_discovery: set_metadata publish round timed out (budget {}s; room stays connected; retry every {}s)",
            budget.as_secs(),
            SET_METADATA_RETRY_INTERVAL_SECS
        );
        if let Some(metrics) = metrics {
            metrics.livekit_set_metadata_timed_out(LiveKitRoomKind::Common);
        }
        st.round_deadline = None;
        return;
    }
    let allow_publish_sdk_call = match st.last_sdk_call {
        None => true,
        Some(t) => now.saturating_duration_since(t) >= SET_METADATA_MIN_SDK_CALL_INTERVAL,
    };
    if !allow_publish_sdk_call {
        return;
    }
    st.sdk_attempt = st.sdk_attempt.saturating_add(1);
    st.last_sdk_call = Some(now);
    match set_daemon_advertisement_metadata_once(
        room,
        "publish",
        st.sdk_attempt,
        intent.to_string(),
    )
    .await
    {
        Ok(()) => {
            log::info!(
                "common_room_discovery: published daemon advertisement for instance_id={}",
                local_id
            );
            st.on_server = true;
            st.round_deadline = None;
        }
        Err(e) => {
            if room.local_participant().metadata() == intent {
                log::info!(
                    "common_room_discovery: published daemon advertisement for instance_id={} (local cache matched after SDK error)",
                    local_id
                );
                st.on_server = true;
                st.round_deadline = None;
            } else if Instant::now() >= deadline {
                log::warn!(
                    "common_room_discovery: set_metadata publish round ended after budget (last err: {e:#}; retry every {}s)",
                    SET_METADATA_RETRY_INTERVAL_SECS
                );
                st.round_deadline = None;
            }
        }
    }
}
