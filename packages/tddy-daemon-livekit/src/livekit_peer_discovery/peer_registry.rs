use crate::livekit_peer_discovery::advertisement::peer_signing_public_keys;
use crate::livekit_peer_discovery::advertisement::PeerDaemon;
use crate::livekit_peer_discovery::advertisement::{
    merge_discovered_peers_ordered, parse_peer_daemon_json, DaemonAdvertisement,
};
use crate::livekit_peer_discovery::LOG_LIVEKIT_PEER_METADATA;
use livekit::prelude::{RemoteParticipant, Room};
use prost::Message;
use std::collections::HashMap;
use std::sync::Arc;
use std::time::Duration;
use tddy_daemon_kernel_api::api::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};
use tddy_daemon_kernel_api::api::peer_forwarding::CommonRoom;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service_api::api::host_registry::{now_unix_ms, HostRegistry, HostSighting};
use tddy_host_service_api::api::multi_host::{
    DaemonInstanceId, EligibleDaemonInfo, EligibleDaemonSource,
};
use tddy_service_interface::proto::project::{
    ListProjectsRequest, ListProjectsResponse, ProjectEntry as ProtoProjectEntry,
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
    pub(super) fn apply_snapshot(&self, next: HashMap<String, PeerDaemon>) -> Vec<String> {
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
    pub(super) fn snapshot_live_known_hosts(&self) -> Vec<EligibleDaemonInfo> {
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
pub(super) fn peer_daemon_from_participant_fields(
    identity: &str,
    metadata: &str,
    local_instance_id: &str,
) -> Option<PeerDaemon> {
    // Browser (`web-`/`browser-`), coder/session (`server…`, `daemon-<uuid>…`), split-agent and
    // remote-git identities are never daemons, even when their metadata looks like an
    // advertisement: each holds a join token that may update its own metadata, and this function's
    // only other evidence is that self-declared metadata. The rule is
    // `tddy_service_interface::may_be_daemon_discovery_identity` — the same function every client-facing mint
    // refuses identities by — so an advertised signing key is only ever read from an identity no
    // client can be minted: one a daemon minted for itself.
    if !tddy_service_interface::may_be_daemon_discovery_identity(identity) {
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
        tddy_host_service_api::api::multi_host::eligible_daemon_entry_for(DaemonInstanceId(
            local_instance_id_for_config(&self.config),
        ))
    }

    /// The local row under the id that survives a restart, for the host registry's join.
    fn local_durable_row(&self) -> EligibleDaemonInfo {
        tddy_host_service_api::api::multi_host::eligible_daemon_entry_for(DaemonInstanceId(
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
pub(super) fn peer_listing_request(session_token: String) -> ListProjectsRequest {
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
