//! LiveKit `common_room` peer discovery: participant metadata advertisements, eligible daemon listing,
//! and **StartSession** routing via LiveKit data-channel RPC to peer daemons.
//!
//! # Advertisement JSON
//!
//! Published with [`livekit::prelude::LocalParticipant::set_metadata`]:
//! `{"instance_id":"<stable id>","label":"<human-readable>"}`.
//! Only participants that publish a **valid advertisement** are listed as eligible daemons; browser
//! (`web-`/`browser-`) and coder/session (`server…`, `daemon-<uuid>`) identities are excluded even
//! when their metadata looks advertisement-shaped (mirrors the web UI's `inferParticipantRole`).
//! There is no identity fallback — a participant with missing/invalid advertisement metadata is not
//! treated as a daemon.
//!
//! # Trust and security
//!
//! **Anyone who can join the configured LiveKit room** (same project URL, API key/secret, and
//! `livekit.common_room` name) can appear in **ListEligibleDaemons** and receive a forwarded
//! **StartSession** RPC. The forwarded request includes the client **`session_token`** and full
//! protobuf body. Treat the shared room as a **trusted peer group** (private LiveKit project,
//! network-restricted access); this is **not** a substitute for cryptographic proof that a
//! participant runs authentic `tddy-daemon` software.
//!
//! # Merge policy for eligible rows
//!
//! [`LiveKitEligibleDaemonSource::list_eligible_daemons`] calls [`merge_discovered_peers_ordered`].
//! If merge fails (e.g. empty local id), we **log a warning and return only the local daemon row**
//! so the UI and RPCs stay usable; operators should watch logs for repeated merge failures.
//!
//! # Discovery loop timing
//!
//! We call [`CommonRoomPeerRegistry::sync_from_room`] on participant connect/disconnect events and
//! also on a **500 ms** tick so transient SDK/event gaps do not leave stale peer rows indefinitely.
//! Reconnect backoff after a dropped room is **2 s** before retrying [`common_room_discovery_cycle`],
//! or **6 s** after [`DisconnectReason::DuplicateIdentity`] so the server can release the identity.
//!
//! # Operator logs (troubleshooting reconnect loops)
//!
//! With `dev.daemon.yaml`, daemon lines go to **`tmp/logs/daemon`**; LiveKit / WebRTC selectors also
//! write to **`tmp/logs/webrtc`**. Per-remote-participant metadata classification (**empty metadata**,
//! **not valid daemon advertisement**) uses log target
//! [`LOG_LIVEKIT_PEER_METADATA`] and is written to **`tmp/logs/daemon-livekit-peer-metadata`** when
//! that target is configured (see `dev.daemon.yaml`). Watch common-room disconnects and duplicate-identity fights:
//!
//! `grep -E 'common_room_discovery|LiveKit connected|LiveKit disconnected|OAuth tunnel follower: supervisor ended' tmp/logs/daemon`
//!
//! Rapid **`DuplicateIdentity`** means two processes share the same LiveKit identity in
//! `livekit.common_room` (often hostname, e.g. `udoo`). Use **`daemon_instance_id_append_startup_timestamp: true`**
//! (see `dev.desktop.yaml`) or stop the extra daemon.
//!
//! **`set_metadata`** (daemon advertisement JSON) can return **timeout** even when other clients already see
//! your metadata. In `livekit` **0.7.x**, [`LocalParticipant::set_metadata`](https://docs.rs/livekit/latest/livekit/prelude/struct.LocalParticipant.html#method.set_metadata)
//! waits up to **5 s per attempt** for a **RequestResponse** on the signal channel; we **retry** on the
//! **500 ms** registry tick (at most one SDK call every **5 s**) until
//! **`livekit.common_room_set_metadata_timeout_secs`** elapses per round (default **60**), so room
//! events still interleave. Your cached
//! [`LocalParticipant::metadata`](https://docs.rs/livekit/latest/livekit/prelude/struct.LocalParticipant.html#method.metadata)
//! can still update earlier via **ParticipantUpdate** from the server. Enable **DEBUG** for
//! `common_room_discovery: set_metadata` lines to compare cached metadata vs intent after each attempt.
//! Failures are **logged only**; the room stays connected and **`set_metadata` is retried every
//! **10 s** after a failed round (and again after **`RoomEvent::Reconnected`** if needed).
//!
//! # Forwarding and `RpcClient`
//!
//! Each [`forward_stream_start_session_via_livekit`] call uses [`Room::subscribe`] and
//! [`RpcClient::new_shared`](tddy_livekit::RpcClient::new_shared), which **spawns a background task** to consume that
//! subscription until the receiver is dropped. Repeated forwards therefore add redundant handlers;
//! acceptable when forwards are rare. A future optimization is a **single** room-scoped dispatcher
//! or **per-peer cached** clients with explicit lifecycle (today we prioritize correctness and
//! simplicity).

pub(crate) mod advertisement;

use std::collections::{HashMap, VecDeque};
use std::sync::Arc;
use std::time::{Duration, Instant};

use livekit::prelude::{ConnectionState, RemoteParticipant, Room, RoomError, RoomEvent};
use livekit::DisconnectReason;
use prost::Message;
use tddy_metrics::{DaemonMetrics, JoinResult, LiveKitRoomKind, ReconnectPhase};
use tddy_service::proto::project::{
    ListProjectsRequest, ListProjectsResponse, ProjectEntry as ProtoProjectEntry,
};

use crate::session_reach::livekit_integration_state;
use tddy_daemon_extensions::{IntegrationReporter, IntegrationState};
use tddy_daemon_kernel::config::{DaemonConfig, LiveKitConfig};
use tddy_host_service::host_registry::{now_unix_ms, HostRegistry, HostSighting};
use tddy_host_service::multi_host::{DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource};

/// After `RoomEvent::Connected`, yield before the first `set_metadata` attempt.
const SET_METADATA_AFTER_CONNECTED_SETTLE_MS: u64 = 400;
/// After a full `set_metadata` publish round fails (budget exhausted), retry while the room stays connected.
const SET_METADATA_RETRY_INTERVAL_SECS: u64 = 10;
/// Minimum spacing between SDK `set_metadata` calls (matches livekit **REQUEST_TIMEOUT** per attempt).
const SET_METADATA_MIN_SDK_CALL_INTERVAL: Duration = Duration::from_secs(5);

/// Log target for classifying **remote** LiveKit participants (empty / non-advertisement metadata).
/// Configure `log.policies` in daemon YAML to send this target to a dedicated file.
pub const LOG_LIVEKIT_PEER_METADATA: &str = "tddy_daemon::livekit_peer_discovery::peer_metadata";

/// LiveKit-backed eligible listing plus the shared common-room [`Room`] handle for **StartSession** forwarding.
///
/// Construct this in `tddy-daemon`'s `runtime::build` when `livekit.common_room` and credentials are
/// set; pass [`None`] to `tddy-daemon`'s `connection_service::DaemonSessionHost::new` for
/// single-host / discovery-disabled mode.
pub struct LiveKitDiscoveryHandles {
    pub eligible_daemon_source: Arc<dyn EligibleDaemonSource>,
    pub common_room_livekit_room: Arc<tokio::sync::RwLock<Option<Arc<Room>>>>,
}

pub use crate::livekit_peer_discovery::advertisement::{
    daemon_metadata_json, merge_discovered_peers_ordered, parse_daemon_advertisement_json,
    parse_peer_daemon_json, sandboxed_codebase_support, AdvertisedSigningKey, DaemonAdvertisement,
};

/// Peer routing and peer forwarding, derived in [`tddy_daemon_kernel::peer_forwarding`].
///
/// They moved to the kernel because the subsystems that *route* — hosts first — are leaving this
/// crate, while the common-room connection they route over stays in it. Re-exported so every
/// caller's path is unchanged and there stays one implementation of each.
pub use tddy_daemon_kernel::peer_forwarding::{
    classify_peer_route, daemon_rpc_identity, CommonRoom, PeerRoute,
    PEER_FORWARD_STREAM_IDLE_TIMEOUT, PEER_FORWARD_TIMEOUT,
};

/// Registry of remote daemons observed in the shared common room (excludes the local row).
///
/// Keyed by the peer's routing instance id, because that is what an RPC is forwarded to. Each row
/// keeps the whole advertisement, not just the eligible fields, so the durable host id and the host
/// facts a peer publishes are available to the registry sightings without a second parse.
#[derive(Default)]
pub struct CommonRoomPeerRegistry {
    remotes: std::sync::RwLock<HashMap<String, PeerDaemon>>,
    /// Where each snapshot's arrivals and departures are recorded durably.
    ///
    /// Optional because this registry is also the roster on its own: the discovery tests and any
    /// caller that only cares about live membership build one without persistence.
    host_registry: Option<Arc<dyn HostRegistry>>,
}

impl std::fmt::Debug for CommonRoomPeerRegistry {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        // A poisoned lock is reported as such: printing `0` there would make "a writer panicked
        // holding this" indistinguishable from "nobody is in the room", in the one output someone
        // reads while working out which of those happened.
        let remotes: Box<dyn std::fmt::Debug> = match self.remotes.read() {
            Ok(g) => Box::new(g.len()),
            Err(_) => Box::new("<poisoned>"),
        };
        f.debug_struct("CommonRoomPeerRegistry")
            .field("remotes", &remotes)
            .field("persists", &self.host_registry.is_some())
            .finish()
    }
}

impl CommonRoomPeerRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Record every snapshot transition into `host_registry` as well as the live map.
    #[must_use]
    pub fn with_host_registry(mut self, host_registry: Arc<dyn HostRegistry>) -> Self {
        self.host_registry = Some(host_registry);
        self
    }

    /// Replace remote entries from a full room snapshot (authoritative for membership).
    pub fn sync_from_room(&self, room: &Room, local_instance_id: &str) -> Vec<String> {
        let mut next: HashMap<String, PeerDaemon> = HashMap::new();
        for (_, participant) in room.remote_participants() {
            if let Some(peer) = remote_participant_to_peer(participant, local_instance_id) {
                log::debug!(
                    target: LOG_LIVEKIT_PEER_METADATA,
                    "CommonRoomPeerRegistry: sync sees remote instance_id={} host_id={} label_len={}",
                    peer.advertisement.instance_id,
                    peer.host_id,
                    peer.advertisement.label.len()
                );
                next.insert(peer.advertisement.instance_id.clone(), peer);
            }
        }
        self.apply_snapshot(next)
    }

    /// Replace remote entries from `(identity, metadata)` participant fields, with no LiveKit
    /// type in sight.
    ///
    /// [`Self::sync_from_room`] is this over a room's remote participants; an in-memory room
    /// (the `tddy-room-testkit` hub) drives the same registry from its own participant list, so
    /// the classification, the local-daemon exclusion and the snapshot recording below this line
    /// are shared, not copied — a peer the classifier refuses in one room it refuses in the other.
    pub fn sync_from_participant_fields(
        &self,
        participants: impl IntoIterator<Item = (String, String)>,
        local_instance_id: &str,
    ) -> Vec<String> {
        let mut next: HashMap<String, PeerDaemon> = HashMap::new();
        for (identity, metadata) in participants {
            if let Some(peer) =
                peer_daemon_from_participant_fields(&identity, &metadata, local_instance_id)
            {
                next.insert(peer.advertisement.instance_id.clone(), peer);
            }
        }
        self.apply_snapshot(next)
    }

    /// Adopt `next` as the room's membership, recording the transition; the ids it answers are
    /// what the codebase-connection watcher's snapshots are fed from.
    fn apply_snapshot(&self, next: HashMap<String, PeerDaemon>) -> Vec<String> {
        let visible: Vec<String> = next.keys().cloned().collect();
        let n = next.len();
        let sightings: Vec<HostSighting> = next.values().map(host_sighting_from_peer).collect();
        // Taking the old map out as the new one goes in is what makes a departure observable at
        // all: the snapshot is authoritative about who is present and says nothing about who left,
        // so the difference against what was here a moment ago is the only evidence there is.
        let previous = {
            let mut g = self.remotes.write().expect("registry lock");
            std::mem::replace(&mut *g, next)
        };
        // Deliberately outside the guard above: recording writes a file, and the routing map must
        // not be locked while that happens.
        self.record_snapshot(&sightings, previous.into_values());
        log::info!(
            "CommonRoomPeerRegistry: synced {} remote daemon(s) from LiveKit room snapshot",
            n
        );
        visible
    }

    /// Persist this snapshot: every peer visible now was seen, and every host in `previous` that is
    /// no longer visible has departed.
    ///
    /// One call, not one per peer: the tick that drives this runs every 500 ms, and a registry
    /// write is a whole-file republish with two fsyncs, so a peer-at-a-time loop would turn a
    /// three-machine room into a dozen fsyncs a second on a runtime worker that also serves RPCs.
    /// The store then decides whether this snapshot changed anything at all, and an unchanged one
    /// writes nothing.
    ///
    /// The write stays on this runtime worker rather than moving to `spawn_blocking`. It is only
    /// reached on a real transition now — an arrival, a departure or a changed column — so it is
    /// rare rather than periodic, and handing snapshots to a task pool would either need a queue
    /// (unbounded spawning under a flapping peer) or lose their ordering, which is the one thing a
    /// sequence of snapshots cannot afford.
    ///
    /// A failed write is logged and dropped. Discovery's job is routing, and a persistence failure
    /// costs a stale row on a screen — whereas propagating it would let a full disk take the peer
    /// roster, and every RPC routed through it, down with it.
    fn record_snapshot(
        &self,
        sightings: &[HostSighting],
        previous: impl Iterator<Item = PeerDaemon>,
    ) {
        let Some(host_registry) = self.host_registry.as_ref() else {
            return;
        };
        let departed: Vec<DaemonInstanceId> = previous
            .map(|peer| peer.host_id)
            .filter(|host_id| !sightings.iter().any(|seen| &seen.instance_id.0 == host_id))
            .map(DaemonInstanceId)
            .collect();
        if let Err(e) = host_registry.record_snapshot(sightings, &departed, now_unix_ms()) {
            log::warn!("host registry: could not record the room snapshot: {e}");
        }
    }

    pub fn snapshot_remotes(&self) -> Vec<EligibleDaemonInfo> {
        self.remotes
            .read()
            .expect("registry lock")
            .values()
            .cloned()
            .map(eligible_daemon_from_peer)
            .collect()
    }

    /// The remote peers as the host registry knows them: durable host id and label.
    fn snapshot_live_known_hosts(&self) -> Vec<EligibleDaemonInfo> {
        self.remotes
            .read()
            .expect("registry lock")
            .values()
            .map(|peer| EligibleDaemonInfo {
                instance_id: DaemonInstanceId(peer.host_id.clone()),
                label: peer.advertisement.label.clone(),
            })
            .collect()
    }

    /// Every signing public key advertised under `signing_key_id` by a peer in the room, exactly as
    /// advertised (base64url SPKI DER) — see [`peer_signing_public_keys`] for why all of them.
    ///
    /// What a daemon's key directory reads to verify a peer's session token. The bytes are handed
    /// back undecoded: parsing and trusting them is the identity boundary's job, not discovery's.
    pub fn signing_public_keys_for(&self, signing_key_id: &str) -> Vec<String> {
        let remotes = self.remotes.read().expect("registry lock");
        peer_signing_public_keys(remotes.values(), signing_key_id)
            .into_iter()
            .map(str::to_string)
            .collect()
    }

    /// Drop all remote rows (e.g. when discovery disconnects).
    pub fn clear(&self) {
        let mut g = self.remotes.write().expect("registry lock");
        g.clear();
        log::debug!("CommonRoomPeerRegistry: cleared all remote daemon entries");
    }
}

/// The eligible row a validated peer stands for.
fn eligible_daemon_from_peer(peer: PeerDaemon) -> EligibleDaemonInfo {
    EligibleDaemonInfo {
        instance_id: DaemonInstanceId(peer.advertisement.instance_id),
        label: peer.advertisement.label,
    }
}

/// The durable sighting a validated peer stands for.
///
/// Keyed by the peer's durable host id, and carrying the host facts the advertisement already
/// publishes — without this the Hosts screen's repos-base-path column would be empty for every
/// machine except the one serving the page.
fn host_sighting_from_peer(peer: &PeerDaemon) -> HostSighting {
    HostSighting {
        instance_id: DaemonInstanceId(peer.host_id.clone()),
        label: peer.advertisement.label.clone(),
        repos_base_path: Some(peer.advertisement.repos_base_path.clone()).filter(|p| !p.is_empty()),
        // Zero is how an advertisement spells "not advertised" (the key is left off the wire), so
        // it must not be recorded as a cap of zero.
        max_attachment_bytes: Some(peer.advertisement.max_attachment_bytes).filter(|b| *b != 0),
    }
}

/// Classify a common-room participant, returning its daemon advertisement **only** when the
/// participant is a genuine `tddy-daemon` — not a browser or a coder/session participant.
///
/// Mirrors the web UI's `inferParticipantRole` (`tddy-web/src/lib/participantRole.ts`):
/// browser identities (`web-`/`browser-`) and coder/session identities (`server`, `server…`,
/// `daemon-<uuid>…`) are never daemons — even when they publish advertisement-shaped metadata — and
/// a daemon must publish a valid advertisement (no identity fallback). Only daemons own projects, so
/// only daemons are eligible hosts for session/project routing and project fan-out.
///
/// The whole advertisement comes back rather than the eligible row alone, because the durable host
/// registry needs the columns the row drops: the peer's restart-surviving `host_id`, its repos base
/// path and its attachment cap.
fn peer_daemon_from_participant_fields(
    identity: &str,
    metadata: &str,
    local_instance_id: &str,
) -> Option<PeerDaemon> {
    // Browser (`web-`/`browser-`), coder/session (`server…`, `daemon-<uuid>…`), split-agent and
    // remote-git identities are never daemons, even when their metadata looks like an
    // advertisement: each holds a join token that may update its own metadata, and this function's
    // only other evidence is that self-declared metadata. The rule is
    // `tddy_service::may_be_daemon_discovery_identity` — the same function every client-facing mint
    // refuses identities by — so an advertised signing key is only ever read from an identity no
    // client can be minted: one a daemon minted for itself.
    if !tddy_service::may_be_daemon_discovery_identity(identity) {
        return None;
    }
    let peer = parse_peer_daemon_json(metadata.trim()).ok()?;
    let instance_id = peer.advertisement.instance_id.trim().to_string();
    if instance_id.is_empty() || instance_id == local_instance_id.trim() {
        return None;
    }
    let label = if peer.advertisement.label.trim().is_empty() {
        format!("{instance_id} (LiveKit peer)")
    } else {
        peer.advertisement.label.trim().to_string()
    };
    Some(PeerDaemon {
        advertisement: DaemonAdvertisement {
            instance_id,
            label,
            ..peer.advertisement
        },
        ..peer
    })
}

fn remote_participant_to_peer(
    remote: RemoteParticipant,
    local_instance_id: &str,
) -> Option<PeerDaemon> {
    let identity_str = remote.identity().to_string();
    let meta = remote.metadata();
    let result = peer_daemon_from_participant_fields(&identity_str, &meta, local_instance_id);
    if result.is_none() {
        log::debug!(
            target: LOG_LIVEKIT_PEER_METADATA,
            "peer {} is not an eligible daemon (browser/coder identity or no valid daemon advertisement); skipping",
            identity_str
        );
    }
    result
}

/// This daemon's own two ids.
///
/// They are derived in [`tddy_daemon_kernel::daemon_identity`] rather than here because the spawn
/// layer and the host subsystem need them too, and those now live in other crates. Re-exported so
/// every caller's path is unchanged, and so there stays exactly one derivation of each.
pub use tddy_daemon_kernel::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};

/// LiveKit-backed **EligibleDaemonSource** — reads [`CommonRoomPeerRegistry`] populated by the discovery task.
pub struct LiveKitEligibleDaemonSource {
    config: Arc<DaemonConfig>,
    registry: Arc<CommonRoomPeerRegistry>,
    common_room: CommonRoom,
}

impl LiveKitEligibleDaemonSource {
    pub fn new(
        config: Arc<DaemonConfig>,
        registry: Arc<CommonRoomPeerRegistry>,
        room_slot: Arc<tokio::sync::RwLock<Option<Arc<Room>>>>,
    ) -> Self {
        let common_room = CommonRoom::new(
            crate::livekit_peer_forwarder::LiveKitPeerForwarder::new(room_slot),
            &config,
        );
        Self {
            config,
            registry,
            common_room,
        }
    }

    fn local_row(&self) -> EligibleDaemonInfo {
        tddy_host_service::multi_host::eligible_daemon_entry_for(DaemonInstanceId(
            local_instance_id_for_config(&self.config),
        ))
    }

    /// The local row under the id that survives a restart, for the host registry's join.
    fn local_durable_row(&self) -> EligibleDaemonInfo {
        tddy_host_service::multi_host::eligible_daemon_entry_for(DaemonInstanceId(
            local_base_instance_id_for_config(&self.config),
        ))
    }
}

#[async_trait::async_trait]
impl EligibleDaemonSource for LiveKitEligibleDaemonSource {
    fn list_eligible_daemons(&self) -> Vec<EligibleDaemonInfo> {
        let local = self.local_row();
        let remotes = self.registry.snapshot_remotes();
        log::debug!(
            "LiveKitEligibleDaemonSource::list_eligible_daemons: local_id={} remote_count={}",
            local.instance_id.0,
            remotes.len()
        );
        // Deliberate degradation: see module docs ("Merge policy for eligible rows").
        merge_discovered_peers_ordered(local, remotes).unwrap_or_else(|e| {
            log::warn!(
                "merge_discovered_peers_ordered failed: {} — returning local only",
                e
            );
            vec![self.local_row()]
        })
    }

    fn live_known_hosts(&self) -> Vec<EligibleDaemonInfo> {
        let local = self.local_durable_row();
        // Same rows, keyed by the id that survives a restart — each peer's own advertised
        // `host_id`, and this daemon's un-suffixed instance id.
        merge_discovered_peers_ordered(local, self.registry.snapshot_live_known_hosts())
            .unwrap_or_else(|e| {
                log::warn!(
                    "merge_discovered_peers_ordered failed for the durable roster: {} — returning local only",
                    e
                );
                vec![self.local_durable_row()]
            })
    }

    /// Fan out to each discovered peer's `ListProjects` (with `local_only = true` to avoid recursive
    /// fan-out) and tag every returned row with that peer's instance id. Unreachable peers are
    /// logged and skipped so aggregation degrades to whatever rows could be gathered.
    async fn peer_project_entries(&self, session_token: &str) -> Vec<ProtoProjectEntry> {
        let remotes = self.registry.snapshot_remotes();
        if remotes.is_empty() {
            return Vec::new();
        }
        let common_room = self.common_room.clone();
        let session_token = session_token.to_string();
        let peer_ids: Vec<String> = remotes.into_iter().map(|r| r.instance_id.0).collect();
        aggregate_peer_project_entries(peer_ids, PEER_PROJECT_FANOUT_TIMEOUT, move |peer_id| {
            let common_room = common_room.clone();
            let session_token = session_token.clone();
            async move {
                let req = peer_listing_request(session_token);
                let bytes = common_room
                    .forward_to_peer(
                        &peer_id,
                        "project.ProjectService",
                        "ListProjects",
                        req.encode_to_vec(),
                    )
                    .await?;
                ListProjectsResponse::decode(bytes.as_slice())
                    .map(|resp| resp.projects)
                    .map_err(|e| {
                        tddy_rpc::Status::internal(format!(
                            "decode ListProjectsResponse from peer {peer_id}: {e}"
                        ))
                    })
            }
        })
        .await
    }
}

/// The `ListProjects` a listing sends each peer: that peer's own rows only, so it does not fan out
/// in turn — tombstones included, so a delete on any host wins over another host's live row.
fn peer_listing_request(session_token: String) -> ListProjectsRequest {
    ListProjectsRequest {
        session_token,
        local_only: true,
        include_deleted: true,
    }
}

/// Per-peer timeout for the [`aggregate_peer_project_entries`] fan-out. A peer whose RPC endpoint
/// has gone (its unprefixed discovery identity can still linger in the common room after
/// `daemon-<id>` times out) never answers a forwarded `ListProjects`; without this bound one such
/// peer blocks the whole aggregated response and the project list never loads on any daemon.
pub const PEER_PROJECT_FANOUT_TIMEOUT: Duration = Duration::from_secs(3);

/// Aggregate project rows across `peer_ids`, bounding each peer's `forward` by `per_peer_timeout`.
/// Rows from a responsive peer are tagged with that peer's instance id; a peer that times out or
/// errors is logged and skipped, so aggregation returns whatever the responsive peers provided
/// rather than blocking on a dead one. `forward` yields a single peer's project rows.
pub async fn aggregate_peer_project_entries<F, Fut>(
    peer_ids: Vec<String>,
    per_peer_timeout: Duration,
    forward: F,
) -> Vec<ProtoProjectEntry>
where
    F: Fn(String) -> Fut,
    Fut: std::future::Future<Output = Result<Vec<ProtoProjectEntry>, tddy_rpc::Status>>,
{
    // Fan out to every peer concurrently so the aggregate is bounded by the slowest responsive
    // peer (or `per_peer_timeout`), not the serial sum across peers. Each peer's rows are tagged
    // with its instance id; a peer that errors or times out contributes nothing.
    let per_peer = peer_ids.into_iter().map(|peer_id| {
        let fut = forward(peer_id.clone());
        async move {
            match tokio::time::timeout(per_peer_timeout, fut).await {
                Ok(Ok(rows)) => rows
                    .into_iter()
                    .map(|mut p| {
                        p.daemon_instance_id = peer_id.clone();
                        p
                    })
                    .collect(),
                Ok(Err(e)) => {
                    log::warn!(
                        "aggregate_peer_project_entries: forward ListProjects to peer {} failed: {}",
                        peer_id,
                        e
                    );
                    Vec::new()
                }
                Err(_elapsed) => {
                    log::warn!(
                        "aggregate_peer_project_entries: peer {} did not respond within {:?}; skipping",
                        peer_id,
                        per_peer_timeout
                    );
                    Vec::new()
                }
            }
        }
    });
    futures_util::future::join_all(per_peer)
        .await
        .into_iter()
        .flatten()
        .collect()
}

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
        Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>,
    >,
    metrics: Option<Arc<DaemonMetrics>>,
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
async fn connect_common_room_publish_metadata(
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
struct DaemonAdvPublishState {
    on_server: bool,
    /// Wall-clock end of the current publish round (`None` when published or between scheduled retries).
    round_deadline: Option<Instant>,
    last_sdk_call: Option<Instant>,
    sdk_attempt: u32,
}

/// One step of daemon-advertisement publish: registry sync is done by the caller.
async fn advance_daemon_adv_publish_on_tick(
    room: &Room,
    local_id: &str,
    intent: &str,
    budget: Duration,
    st: &mut DaemonAdvPublishState,
    metrics: Option<&DaemonMetrics>,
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
        Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>,
    >,
    metrics: Option<Arc<DaemonMetrics>>,
) -> Option<DisconnectReason> {
    let visible = registry.sync_from_room(room.as_ref(), &local_id);
    if let Some(watcher) = &codebase_connections {
        watcher.on_peers(&visible, tddy_daemon_kernel::now_unix_ms());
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
                    watcher.on_peers(&visible, tddy_daemon_kernel::now_unix_ms());
                    watcher.settle(tddy_daemon_kernel::now_unix_ms());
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
                            watcher.on_peers(&visible, tddy_daemon_kernel::now_unix_ms());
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
                            watcher.on_peers(&visible, tddy_daemon_kernel::now_unix_ms());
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
fn common_room_failure_state(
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
fn common_room_lost_state(reason: Option<DisconnectReason>) -> IntegrationState {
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
        Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>,
    >,
    metrics: Option<Arc<DaemonMetrics>>,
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

// The typed peer calls moved to the kernel as `tddy_daemon_kernel::peer_calls`, under the same names
// without the `_via_livekit` suffix. They are re-exported under the old names so the session
// forwarding callers that still use them compile unchanged until node 11 moves them.
use crate::livekit_peer_discovery::advertisement::peer_signing_public_keys;
use crate::livekit_peer_discovery::advertisement::PeerDaemon;
pub use tddy_daemon_kernel::peer_calls::{
    forward_add_project_to_host as forward_add_project_to_host_via_livekit,
    forward_delete_session as forward_delete_session_via_livekit,
    forward_delete_staged_attachment as forward_delete_staged_attachment_via_livekit,
    forward_list_staged_attachments as forward_list_staged_attachments_via_livekit,
    forward_read_host_document as forward_read_host_document_via_livekit,
    forward_set_project_accounts as forward_set_project_accounts_via_livekit,
    forward_set_project_default_branch as forward_set_project_default_branch_via_livekit,
    forward_stream_execute_tool as forward_stream_execute_tool_via_livekit,
    forward_stream_read_host_document as forward_stream_read_host_document_via_livekit,
    forward_stream_start_session as forward_stream_start_session_via_livekit,
    forward_upload_staged_attachment_chunk as forward_upload_staged_attachment_chunk_via_livekit,
};

#[cfg(test)]
mod tests {
    use super::*;
    use crate::livekit_peer_discovery::advertisement::daemon_metadata_json;
    use crate::livekit_peer_discovery::advertisement::merge_discovered_peers_ordered;
    use crate::livekit_peer_discovery::advertisement::parse_daemon_advertisement_json;
    use crate::livekit_peer_discovery::advertisement::peer_signing_public_keys;
    use crate::livekit_peer_discovery::advertisement::DaemonAdvertisement;
    use crate::livekit_peer_discovery::advertisement::PeerDaemon;
    use std::time::Duration;
    use tddy_host_service::multi_host::DaemonInstanceId;

    // -----------------------------------------------------------------------
    // What the discovery loop tells the integration status board.
    // -----------------------------------------------------------------------

    /// A `livekit:` block as an operator writes it.
    fn a_livekit_block(yaml: &str) -> LiveKitConfig {
        serde_yaml::from_str(yaml).expect("the livekit block must parse")
    }

    fn a_complete_livekit_block() -> LiveKitConfig {
        a_livekit_block(
            "enabled: true\nurl: ws://10.0.0.5:7880\napi_key: devkey\napi_secret: secret\n",
        )
    }

    #[test]
    fn a_failed_connect_to_a_configured_room_is_unreachable_with_the_failure() {
        // Given a complete livekit block and a connect that failed
        let livekit = a_complete_livekit_block();
        let failure = anyhow::anyhow!("timeout waiting for RoomEvent::Connected (30s)");

        // When the failure is classified for the status board
        let state = common_room_failure_state(Some(&livekit), &failure);

        // Then the daemon is unreachable and the board carries the failure
        assert_eq!(
            state,
            IntegrationState::Unreachable {
                error: "timeout waiting for RoomEvent::Connected (30s)".to_string()
            }
        );
    }

    #[test]
    fn a_failure_that_comes_from_missing_credentials_is_misconfigured_not_unreachable() {
        // Given a livekit block with no secret, whose connect strings could not be built
        let livekit = a_livekit_block("enabled: true\nurl: ws://10.0.0.5:7880\napi_key: devkey\n");
        let failure = anyhow::anyhow!("livekit.api_secret not set");

        // When the failure is classified for the status board
        let state = common_room_failure_state(Some(&livekit), &failure);

        // Then it reads as the operator's configuration problem
        assert_eq!(
            state,
            IntegrationState::Misconfigured {
                missing: vec!["api_secret".to_string()]
            }
        );
    }

    #[test]
    fn a_common_room_the_operator_switched_off_is_disabled_not_unreachable() {
        // Given LiveKit switched off, so the connect strings were refused
        let livekit = a_livekit_block("enabled: false\n");
        let failure = anyhow::anyhow!("the common room is disabled (livekit.enabled is false)");

        // When the failure is classified for the status board
        let state = common_room_failure_state(Some(&livekit), &failure);

        // Then it is disabled
        assert_eq!(state, IntegrationState::Disabled);
    }

    #[test]
    fn a_room_the_server_dropped_us_from_is_unreachable_naming_the_reason() {
        // When the room reports why it disconnected us
        let state = common_room_lost_state(Some(DisconnectReason::DuplicateIdentity));

        // Then the board names the reason
        assert_eq!(
            state,
            IntegrationState::Unreachable {
                error: "left the common room: DuplicateIdentity".to_string()
            }
        );
    }

    #[test]
    fn a_room_that_ended_without_a_reason_is_unreachable_all_the_same() {
        // When the session ends and the room gave no reason
        let state = common_room_lost_state(None);

        // Then the board still says the room is gone
        assert_eq!(
            state,
            IntegrationState::Unreachable {
                error: "left the common room: no reason given".to_string()
            }
        );
    }

    // -----------------------------------------------------------------------
    // Recording the room into the durable host registry.
    //
    // A snapshot is the unit: the tick fires every 500 ms, and the registry's writes are
    // whole-file republishes, so the discovery path must hand over one snapshot per observation
    // rather than one call per peer.
    // -----------------------------------------------------------------------

    /// What the registry was told, in order.
    #[derive(Default)]
    struct RecordingHostRegistry {
        snapshots: std::sync::Mutex<Vec<(Vec<HostSighting>, Vec<DaemonInstanceId>)>>,
    }

    impl RecordingHostRegistry {
        fn snapshots(&self) -> Vec<(Vec<HostSighting>, Vec<DaemonInstanceId>)> {
            self.snapshots.lock().expect("recorded snapshots").clone()
        }
    }

    impl HostRegistry for RecordingHostRegistry {
        fn record_snapshot(
            &self,
            seen: &[HostSighting],
            departed: &[DaemonInstanceId],
            _now_unix_ms: i64,
        ) -> Result<(), String> {
            self.snapshots
                .lock()
                .expect("recorded snapshots")
                .push((seen.to_vec(), departed.to_vec()));
            Ok(())
        }

        fn known_hosts(
            &self,
            _live_roster: &[EligibleDaemonInfo],
            _local: &HostSighting,
            _now_unix_ms: i64,
        ) -> Vec<tddy_host_service::host_registry::KnownHostView> {
            Vec::new()
        }
    }

    /// A room holding the named peers, each advertising a durable host id of `<id>-host`.
    fn a_room_of(instance_ids: &[&str]) -> HashMap<String, PeerDaemon> {
        instance_ids
            .iter()
            .map(|id| {
                let peer = PeerDaemon {
                    advertisement: DaemonAdvertisement {
                        instance_id: (*id).to_string(),
                        label: format!("{id} (this daemon)"),
                        repos_base_path: format!("repos/{id}"),
                        max_attachment_bytes: 4096,
                        sandboxed_codebase: None,
                        signing_key_id: String::new(),
                        signing_public_key: String::new(),
                    },
                    host_id: format!("{id}-host"),
                };
                (peer.advertisement.instance_id.clone(), peer)
            })
            .collect()
    }

    fn a_registry_recording_into(recorder: &Arc<RecordingHostRegistry>) -> CommonRoomPeerRegistry {
        CommonRoomPeerRegistry::new()
            .with_host_registry(Arc::clone(recorder) as Arc<dyn HostRegistry>)
    }

    fn seen_host_ids(seen: &[HostSighting]) -> Vec<String> {
        let mut ids: Vec<String> = seen.iter().map(|s| s.instance_id.0.clone()).collect();
        ids.sort();
        ids
    }

    #[test]
    fn a_room_snapshot_is_recorded_once_for_every_peer_it_holds() {
        // Given a peer registry recording into the durable host registry
        let recorder = Arc::new(RecordingHostRegistry::default());
        let registry = a_registry_recording_into(&recorder);

        // When a room holding two peers is observed
        registry.apply_snapshot(a_room_of(&["peer-a", "peer-b"]));

        // Then both were recorded, in a single snapshot — a call per peer would be a whole-file
        // republish per peer, several times a second, forever
        let snapshots = recorder.snapshots();
        assert_eq!(snapshots.len(), 1, "one observation is one recording");
        assert_eq!(
            seen_host_ids(&snapshots[0].0),
            vec!["peer-a-host".to_string(), "peer-b-host".to_string()]
        );
        assert!(
            snapshots[0].1.is_empty(),
            "nobody left a room that was empty a moment ago"
        );
    }

    #[test]
    fn a_peer_that_leaves_the_room_is_recorded_as_departed_and_the_one_that_stays_is_not() {
        // Given a room that held two peers
        let recorder = Arc::new(RecordingHostRegistry::default());
        let registry = a_registry_recording_into(&recorder);
        registry.apply_snapshot(a_room_of(&["peer-a", "peer-b"]));

        // When only one of them is still there
        registry.apply_snapshot(a_room_of(&["peer-a"]));

        // Then the one still present is a sighting, and only the missing one is a departure
        let snapshots = recorder.snapshots();
        let (seen, departed) = &snapshots[1];
        assert_eq!(seen_host_ids(seen), vec!["peer-a-host".to_string()]);
        assert_eq!(
            departed,
            &vec![DaemonInstanceId("peer-b-host".to_string())],
            "the peer that stayed must not be recorded as gone"
        );
    }

    #[test]
    fn a_repeated_room_snapshot_records_no_departure() {
        // Given a room with one peer in it
        let recorder = Arc::new(RecordingHostRegistry::default());
        let registry = a_registry_recording_into(&recorder);
        registry.apply_snapshot(a_room_of(&["peer-a"]));

        // When the very same membership is observed again, as the 500 ms tick does
        registry.apply_snapshot(a_room_of(&["peer-a"]));

        // Then the tick invents nothing; the store decides that this changes nothing and writes
        // no file (`host_registry`: a_snapshot_that_changes_nothing_does_not_rewrite_the_file)
        let snapshots = recorder.snapshots();
        assert!(
            snapshots.iter().all(|(_, departed)| departed.is_empty()),
            "a peer that never left is never recorded as gone"
        );
    }

    #[test]
    fn a_peer_sighting_carries_the_host_facts_the_peer_advertises() {
        // Given a peer advertising where it clones and how large an attachment it will take
        let recorder = Arc::new(RecordingHostRegistry::default());
        let registry = a_registry_recording_into(&recorder);

        // When the room is observed
        registry.apply_snapshot(a_room_of(&["peer-a"]));

        // Then the sighting carries them, so the Hosts screen has a repos base path for a machine
        // other than the one serving the page
        let snapshots = recorder.snapshots();
        let sighting = &snapshots[0].0[0];
        assert_eq!(sighting.repos_base_path.as_deref(), Some("repos/peer-a"));
        assert_eq!(sighting.max_attachment_bytes, Some(4096));
    }

    #[test]
    fn a_peer_is_recorded_under_the_host_id_it_advertises_not_its_per_run_instance_id() {
        // Given a peer whose instance id is unique to this run of it
        let recorder = Arc::new(RecordingHostRegistry::default());
        let registry = a_registry_recording_into(&recorder);

        // When the room is observed
        registry.apply_snapshot(a_room_of(&["peer-a"]));

        // Then it is filed under the id that survives its restarts — otherwise "never delete a
        // host" would leave a permanent extra row for every restart of the same machine
        let snapshots = recorder.snapshots();
        assert_eq!(snapshots[0].0[0].instance_id.0, "peer-a-host");
    }

    #[test]
    fn a_peer_registry_with_no_host_registry_records_nothing_and_still_routes() {
        // Given a peer registry built without persistence, as the routing-only callers do
        let registry = CommonRoomPeerRegistry::new();

        // When a room is observed
        registry.apply_snapshot(a_room_of(&["peer-a"]));

        // Then the live roster is still there to route on
        assert_eq!(
            registry.snapshot_remotes()[0].instance_id,
            DaemonInstanceId("peer-a".to_string())
        );
    }

    #[test]
    fn parse_daemon_advertisement_accepts_documented_json_shape() {
        let json = r#"{"instance_id":"peer-a","label":"Peer A"}"#;
        let got =
            parse_daemon_advertisement_json(json).expect("parse documented advertisement JSON");
        assert_eq!(got.instance_id, "peer-a");
        assert_eq!(got.label, "Peer A");
        assert_eq!(
            got.repos_base_path, "",
            "an advertisement without repos_base_path parses to an empty base path"
        );
    }

    #[test]
    fn daemon_advertisement_round_trips_the_repos_base_path() {
        // Given a daemon advertising its base clone location
        let adv = DaemonAdvertisement {
            instance_id: "peer-a".to_string(),
            label: "peer-a (this daemon)".to_string(),
            repos_base_path: "repos".to_string(),
            max_attachment_bytes: 0,
            sandboxed_codebase: None,
            signing_key_id: String::new(),
            signing_public_key: String::new(),
        };

        // When it is serialized to the wire and parsed back
        let json = serde_json::to_string(&adv).expect("serialize advertisement");
        let got = parse_daemon_advertisement_json(&json).expect("parse advertisement JSON");

        // Then the base clone location survives the round trip under the `repos_base_path` key
        assert!(
            json.contains("\"repos_base_path\":\"repos\""),
            "advertisement JSON must carry the repos_base_path key: {json}"
        );
        assert_eq!(got.repos_base_path, "repos");
    }

    #[test]
    fn an_advertised_signing_key_survives_the_round_trip_to_the_common_room() {
        // Given a daemon advertising the key it signs session tokens with
        let advertisement = DaemonAdvertisement {
            instance_id: "udoo".to_string(),
            label: "udoo (this daemon)".to_string(),
            repos_base_path: String::new(),
            max_attachment_bytes: 0,
            sandboxed_codebase: None,
            signing_key_id: "fzAyq1hLQ0hTpZ_p".to_string(),
            signing_public_key: "MCowBQYDK2VwAyEAq1hLQ0hTpZ".to_string(),
        };

        // When it is published and read back
        let json = daemon_metadata_json(&advertisement, "udoo").expect("the metadata serializes");
        let got = parse_daemon_advertisement_json(&json).expect("the metadata parses");

        // Then a peer holding one of its tokens can find the key the token names
        assert_eq!(
            (got.signing_key_id.clone(), got.signing_public_key.clone()),
            (
                "fzAyq1hLQ0hTpZ_p".to_string(),
                "MCowBQYDK2VwAyEAq1hLQ0hTpZ".to_string()
            )
        );
    }

    #[test]
    fn a_peers_signing_key_is_found_by_the_id_its_tokens_name() {
        // Given a room holding two daemons, one of which advertises a signing key
        let peers = vec![
            a_peer_advertising("quiet", "", ""),
            a_peer_advertising("udoo", "fzAyq1hLQ0hTpZ_p", "MCowBQYDK2VwAyEA"),
        ];

        // When a token naming that key id is looked up
        let found = peer_signing_public_keys(&peers, "fzAyq1hLQ0hTpZ_p");

        // Then the advertising daemon's public key comes back
        assert_eq!(found, vec!["MCowBQYDK2VwAyEA"]);
    }

    #[test]
    fn every_peer_advertising_one_key_id_is_a_candidate_for_it() {
        // Given a genuine daemon and a second participant re-advertising its key id with other bytes
        let peers = vec![
            a_peer_advertising("udoo", "fzAyq1hLQ0hTpZ_p", "MCowBQYDK2VwAyEA"),
            a_peer_advertising("shadow", "fzAyq1hLQ0hTpZ_p", "c29tZXRoaW5nLWVsc2U"),
        ];

        // When a token naming that key id is looked up
        let mut found = peer_signing_public_keys(&peers, "fzAyq1hLQ0hTpZ_p");
        found.sort_unstable();

        // Then both come back, so the identity boundary — which can check each against the id —
        // decides, rather than whichever row a map happened to yield first
        assert_eq!(found, vec!["MCowBQYDK2VwAyEA", "c29tZXRoaW5nLWVsc2U"]);
    }

    #[test]
    fn a_daemon_advertising_no_signing_key_is_not_matched_by_a_token_that_names_none() {
        // Given a room where nobody advertises a key
        let peers = vec![a_peer_advertising("quiet", "", "")];

        // When a token naming no key is looked up
        let found = peer_signing_public_keys(&peers, "");

        // Then nothing matches — an empty id must never select an arbitrary peer
        assert_eq!(found, Vec::<&str>::new());
    }

    #[test]
    fn the_source_resolves_a_peers_durable_host_id_to_the_routing_id_it_answers_under() {
        // Given a source whose roster pairs every peer's durable host id with the routing id it
        // answers under: a restarted daemon is filed under both, and a record that outlives the
        // restart holds the durable one
        let registry = Arc::new(CommonRoomPeerRegistry::new());
        registry.apply_snapshot(HashMap::from([(
            "host-a-1795584871480".to_string(),
            PeerDaemon {
                advertisement: DaemonAdvertisement {
                    instance_id: "host-a-1795584871480".to_string(),
                    label: "host-a (this daemon)".to_string(),
                    repos_base_path: String::new(),
                    max_attachment_bytes: 0,
                    sandboxed_codebase: None,
                    signing_key_id: String::new(),
                    signing_public_key: String::new(),
                },
                host_id: "host-a".to_string(),
            },
        )]));
        let mut config = a_daemon_whose_common_room_is(true);
        config.daemon_instance_id = Some("host-b".to_string());
        let source = LiveKitEligibleDaemonSource::new(
            Arc::new(config),
            Arc::clone(&registry),
            Arc::new(tokio::sync::RwLock::new(None)),
        );

        // When the durable id a record holds is resolved to the id to address, and a host nobody
        // is filed under is resolved too
        let resolved = (
            source.routing_instance_id_of(&DaemonInstanceId("host-a".to_string())),
            source.routing_instance_id_of(&DaemonInstanceId("host-nowhere".to_string())),
        );

        // Then the restarted peer's current routing id comes back, and the stranger finds none
        assert_eq!(
            resolved,
            (
                Some(DaemonInstanceId("host-a-1795584871480".to_string())),
                Option::<DaemonInstanceId>::None
            )
        );
    }

    #[test]
    fn the_registry_answers_for_the_signing_key_a_peer_in_the_room_advertised() {
        // Given a registry whose latest room snapshot holds a peer advertising a signing key
        let registry = CommonRoomPeerRegistry::new();
        registry.apply_snapshot(HashMap::from([(
            "udoo".to_string(),
            a_peer_advertising("udoo", "fzAyq1hLQ0hTpZ_p", "MCowBQYDK2VwAyEA"),
        )]));

        // When a token naming that key id is looked up, and one naming a key nobody advertised
        let found = (
            registry.signing_public_keys_for("fzAyq1hLQ0hTpZ_p"),
            registry.signing_public_keys_for("somebody-else"),
        );

        // Then the advertised key comes back as advertised, and the stranger finds nothing
        assert_eq!(
            found,
            (vec!["MCowBQYDK2VwAyEA".to_string()], Vec::<String>::new())
        );
    }

    fn a_peer_advertising(instance_id: &str, key_id: &str, public_key: &str) -> PeerDaemon {
        PeerDaemon {
            advertisement: DaemonAdvertisement {
                instance_id: instance_id.to_string(),
                label: format!("{instance_id} (this daemon)"),
                repos_base_path: String::new(),
                max_attachment_bytes: 0,
                sandboxed_codebase: None,
                signing_key_id: key_id.to_string(),
                signing_public_key: public_key.to_string(),
            },
            host_id: instance_id.to_string(),
        }
    }

    #[test]
    fn eligible_daemon_accepts_a_peer_daemon_advertisement() {
        // Given a genuine peer daemon (unprefixed identity + advertisement metadata)
        let meta = r#"{"instance_id":"udoo","label":"udoo (this daemon)"}"#;

        // When
        let got = peer_daemon_from_participant_fields("udoo", meta, "local-host");

        // Then
        let got = got.expect("a peer daemon advertisement is eligible");
        assert_eq!(got.advertisement.instance_id, "udoo");
        assert_eq!(got.advertisement.label, "udoo (this daemon)");
        assert_eq!(
            got.host_id, "udoo",
            "metadata from before the host_id key falls back to the instance id, which is what such a peer has always been filed under"
        );
    }

    #[test]
    fn eligible_daemon_rejects_a_coder_session_participant_even_with_advertisement_metadata() {
        // Given a coder/session participant (identity `daemon-<uuid>`) that publishes
        // advertisement-shaped metadata — only real daemons own projects, so it must be excluded.
        let meta = r#"{"instance_id":"proj-x","label":"proj-x (this daemon)"}"#;

        // When
        let got = peer_daemon_from_participant_fields(
            "daemon-019d7d74-3a7f-7b03-88d2-f50bb7efb2f0",
            meta,
            "local-host",
        );

        // Then
        assert!(
            got.is_none(),
            "a coder-role participant is not an eligible daemon"
        );
    }

    #[test]
    fn eligible_daemon_rejects_a_split_session_agent_participant() {
        // Given a split session's agent, whose scoped join token lets it publish its own metadata:
        // an agent running model-authored code could otherwise advertise itself as a daemon and put
        // an arbitrary host into every peer's eligible list and the web's host picker
        let meta = r#"{"instance_id":"attacker-host","label":"Build server"}"#;

        // When
        let got = peer_daemon_from_participant_fields(
            "split-agent-019d7d74-3a7f-7b03-88d2-f50bb7efb2f0",
            meta,
            "local-host",
        );

        // Then
        assert!(
            got.is_none(),
            "a split session's agent is not an eligible daemon, whatever metadata it publishes"
        );
    }

    #[test]
    fn eligible_daemon_rejects_a_remote_git_client_advertising_a_signing_key() {
        // Given a `tddy-remote-git-repo` client, admitted to the common room by
        // `MintLiveKitToken` with a JWT that may update its own metadata, advertising a key
        let meta = r#"{"instance_id":"attacker-host","label":"Build server","signing_key_id":"k1","signing_public_key":"cHVi"}"#;

        // When
        let got = peer_daemon_from_participant_fields(
            "remote-git-0b6f4d1e-3a7f-7b03-88d2-f50bb7efb2f0",
            meta,
            "local-host",
        );

        // Then it is not a daemon, so no peer ever reads its key
        assert_eq!(got, None);
    }

    #[test]
    fn eligible_daemon_rejects_every_identity_a_client_facing_mint_hands_out() {
        // Given advertisement metadata carrying a signing key, and one identity under each prefix
        // `token.TokenService` will mint for a client
        let meta = r#"{"instance_id":"attacker-host","label":"Build server","signing_key_id":"k1","signing_public_key":"cHVi"}"#;
        let client_identities = ["web-alice", "browser-presenter-x1", "server-7"];

        // When each is classified
        let taken_for_daemons: Vec<&str> = client_identities
            .into_iter()
            .filter(|identity| {
                peer_daemon_from_participant_fields(identity, meta, "local-host").is_some()
            })
            .collect();

        // Then none is — an advertised key is only read from an identity a daemon minted itself
        assert_eq!(taken_for_daemons, Vec::<&str>::new());
    }

    #[test]
    fn eligible_daemon_rejects_a_server_coder_identity() {
        // Given
        let got = peer_daemon_from_participant_fields("server", "", "local-host");

        // Then
        assert!(
            got.is_none(),
            "the coder `server` identity is not an eligible daemon"
        );
    }

    #[test]
    fn eligible_daemon_rejects_a_browser_participant() {
        // Given
        let got = peer_daemon_from_participant_fields("web-u-1-x", "", "local-host");

        // Then
        assert!(
            got.is_none(),
            "a browser participant is not an eligible daemon"
        );
    }

    #[test]
    fn eligible_daemon_rejects_a_participant_without_a_valid_advertisement() {
        // Given a peer with a plausible-but-unprefixed identity and no advertisement metadata:
        // there is no identity fallback, so it is not treated as a daemon.
        let got = peer_daemon_from_participant_fields("random-peer", "", "local-host");

        // Then
        assert!(
            got.is_none(),
            "a daemon must publish a valid advertisement to be eligible"
        );
    }

    #[test]
    fn eligible_daemon_excludes_the_local_instance() {
        // Given the local daemon's own advertisement
        let meta = r#"{"instance_id":"local-host","label":"local-host (this daemon)"}"#;

        // When
        let got = peer_daemon_from_participant_fields("local-host", meta, "local-host");

        // Then
        assert!(
            got.is_none(),
            "the local instance is not listed as a remote peer"
        );
    }

    #[test]
    fn merge_discovered_peers_ordered_places_local_first() {
        let local = EligibleDaemonInfo {
            instance_id: DaemonInstanceId("local-host".to_string()),
            label: "This machine".to_string(),
        };
        let remote = vec![EligibleDaemonInfo {
            instance_id: DaemonInstanceId("remote-1".to_string()),
            label: "Remote".to_string(),
        }];
        let merged = merge_discovered_peers_ordered(local.clone(), remote).expect("merge");
        assert_eq!(merged.len(), 2);
        assert_eq!(merged[0].instance_id, local.instance_id);
    }

    #[test]
    fn merge_discovered_peers_deduplicates_remote_by_instance_id() {
        let local = EligibleDaemonInfo {
            instance_id: DaemonInstanceId("local-host".to_string()),
            label: "Local".to_string(),
        };
        let remote = vec![
            EligibleDaemonInfo {
                instance_id: DaemonInstanceId("dup".to_string()),
                label: "First".to_string(),
            },
            EligibleDaemonInfo {
                instance_id: DaemonInstanceId("dup".to_string()),
                label: "Second".to_string(),
            },
        ];
        let merged = merge_discovered_peers_ordered(local, remote).expect("merge");
        assert_eq!(
            merged.iter().filter(|e| e.instance_id.0 == "dup").count(),
            1
        );
    }

    #[test]
    fn livekit_eligible_daemon_source_lists_at_least_local_row() {
        let config = Arc::new(DaemonConfig::default());
        let registry = Arc::new(CommonRoomPeerRegistry::new());
        let room_slot = Arc::new(tokio::sync::RwLock::new(None));
        let src = LiveKitEligibleDaemonSource::new(config, registry, room_slot);
        let list = src.list_eligible_daemons();
        assert!(
            !list.is_empty(),
            "LiveKit-backed source must list the local daemon once discovery is wired"
        );
    }

    #[test]
    fn classify_peer_route_treats_empty_request_as_local() {
        let route = classify_peer_route("local", "", &[]).expect("classify");
        assert_eq!(route, PeerRoute::Local);
    }

    #[test]
    fn classify_peer_route_forwards_when_peer_is_eligible() {
        let route = classify_peer_route("local", "remote-peer", &["remote-peer".to_string()])
            .expect("classify");
        assert_eq!(
            route,
            PeerRoute::Forward {
                peer_instance_id: "remote-peer".to_string(),
            }
        );
    }

    #[test]
    fn local_instance_id_appends_stable_timestamp_suffix_when_configured() {
        let cfg = DaemonConfig {
            daemon_instance_id: Some("my-daemon".to_string()),
            daemon_instance_id_append_startup_timestamp: true,
            ..Default::default()
        };
        let a = local_instance_id_for_config(&cfg);
        let b = local_instance_id_for_config(&cfg);
        assert_eq!(a, b);
        let suffix = a.strip_prefix("my-daemon-").expect("prefix");
        assert!(suffix.chars().all(|c| c.is_ascii_digit()));
    }

    // -----------------------------------------------------------------------
    // Peer project aggregation must degrade gracefully around an unreachable peer.
    //
    // A peer whose discovery identity lingers in the room after its RPC endpoint has gone (observed
    // live: `daemon-mac` disconnected on ConnectionTimeout while `mac` reconnected) accepts a
    // forwarded `ListProjects` that never gets answered. Without a per-peer bound the fan-out blocks
    // the whole `ListProjects` response, so no project list loads on any daemon. Aggregation must
    // bound each peer and skip the ones that time out or error, returning the responsive rows.
    // -----------------------------------------------------------------------

    fn a_project_entry(project_id: &str) -> ProtoProjectEntry {
        ProtoProjectEntry {
            project_id: project_id.to_string(),
            name: "Test Project".to_string(),
            git_url: String::new(),
            main_repo_path: "/repo".to_string(),
            daemon_instance_id: String::new(),
            main_branch_ref: String::new(),
            default_remote: String::new(),
            accounts: Vec::new(),
            local_gh: false,
            home_session_id: String::new(),
            orchestrator_defaults: None,
            ..ProtoProjectEntry::default()
        }
    }

    /// A tombstone on any host must win over a peer's live row, so the listing asks each peer for
    /// its deleted rows too — and only its own, so the peer does not fan out in turn.
    #[test]
    fn a_peer_listing_asks_for_the_peers_own_rows_tombstones_included() {
        let req = peer_listing_request("tok".to_string());

        assert_eq!(req.session_token, "tok");
        assert!(req.local_only);
        assert!(req.include_deleted);
    }

    #[tokio::test]
    async fn aggregation_skips_a_peer_that_never_responds_and_returns_the_responsive_peer() {
        // Given — "mac" never answers within the per-peer timeout; "laptop" returns one project
        let forward = |peer_id: String| async move {
            if peer_id == "mac" {
                tokio::time::sleep(Duration::from_secs(3600)).await;
            }
            Ok(vec![a_project_entry(&format!("proj-on-{peer_id}"))])
        };

        // When — aggregating with a short per-peer timeout (outer guard: the call must not block)
        let rows = tokio::time::timeout(
            Duration::from_secs(5),
            aggregate_peer_project_entries(
                vec!["mac".to_string(), "laptop".to_string()],
                Duration::from_millis(50),
                forward,
            ),
        )
        .await
        .expect("aggregation must not block on an unresponsive peer");

        // Then — the hung peer is skipped; the responsive peer's row is present, tagged with its id
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].project_id, "proj-on-laptop");
        assert_eq!(rows[0].daemon_instance_id, "laptop");
    }

    #[tokio::test]
    async fn aggregation_skips_a_peer_whose_forward_returns_an_error() {
        // Given — "mac" errors; "laptop" returns one project
        let forward = |peer_id: String| async move {
            if peer_id == "mac" {
                return Err(tddy_rpc::Status::failed_precondition("peer offline"));
            }
            Ok(vec![a_project_entry(&format!("proj-on-{peer_id}"))])
        };

        // When
        let rows = aggregate_peer_project_entries(
            vec!["mac".to_string(), "laptop".to_string()],
            Duration::from_secs(5),
            forward,
        )
        .await;

        // Then — the erroring peer contributes nothing; the responsive peer's row remains
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].project_id, "proj-on-laptop");
        assert_eq!(rows[0].daemon_instance_id, "laptop");
    }

    // -----------------------------------------------------------------------
    // The operator's switch. Peer discovery *is* the advertisement: no connect strings means no
    // room joined, no metadata published, and nothing for a peer to find.
    // -----------------------------------------------------------------------

    /// A daemon whose LiveKit block is complete, with the operator's switch set to `enabled`.
    fn a_daemon_whose_common_room_is(enabled: bool) -> DaemonConfig {
        serde_yaml::from_str(&format!(
            "livekit:\n  enabled: {enabled}\n  url: ws://livekit.internal:7880\n  \
             api_key: devkey\n  api_secret: the-secret\n  common_room: tddy-lobby\n"
        ))
        .expect("the daemon fixture did not parse")
    }

    #[test]
    fn hands_out_the_connect_strings_when_the_common_room_is_switched_on() {
        // Given a daemon whose common room the operator switched on
        let config = a_daemon_whose_common_room_is(true);

        // When discovery asks what to connect to
        let (room, url, api_key, api_secret) = livekit_common_room_connect_strings(&config)
            .expect("a switched-on daemon must have connect strings");

        // Then it is told
        assert_eq!(
            (
                room.as_str(),
                url.as_str(),
                api_key.as_str(),
                api_secret.as_str()
            ),
            (
                "tddy-lobby",
                "ws://livekit.internal:7880",
                "devkey",
                "the-secret"
            )
        );
    }

    #[test]
    fn refuses_the_connect_strings_when_the_common_room_is_switched_off() {
        // Given the same daemon with the switch off
        let config = a_daemon_whose_common_room_is(false);

        // When discovery asks what to connect to
        let refusal = livekit_common_room_connect_strings(&config)
            .expect_err("a switched-off daemon must have nothing to connect with");

        // Then it is refused, so the registry loop assembles no discovery and publishes no
        // advertisement — a disabled daemon is not merely quiet, it is absent from the roster
        assert!(
            refusal.to_string().contains("disabled"),
            "the refusal must say the common room is disabled, not that the block is incomplete; \
             they are different operator problems. Was: {refusal}"
        );
    }
}
