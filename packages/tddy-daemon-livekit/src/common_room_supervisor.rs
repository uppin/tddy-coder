//! The daemon's common-room connection, owned by a supervisor that can be reconfigured while the
//! daemon runs.
//!
//! A daemon is present in its common room twice — the RPC participant serving the roster under
//! `daemon-{instance}`, and the discovery participant publishing this daemon's advertisement — and
//! both are defined by the LiveKit block. When an operator edits that block through
//! `tddy-daemon`'s `daemon_config_service`, neither can stay as it was: the room they are in is no longer
//! the room the daemon is configured for.
//!
//! So the connection lives here, behind a [`watch`] channel. [`SupervisedCommonRoom::reconfigure`]
//! publishes the room the daemon should now be in; [`CommonRoomSupervisorTask`] owns whatever is
//! running and reconciles it. The order is always **down, then up**: the running connection is torn
//! down before anything replaces it, so a configuration that cannot be joined leaves the daemon
//! disconnected rather than quietly on the room it was told to leave.
//!
//! What joining actually involves is behind [`CommonRoomConnector`], so the supervisor's lifecycle
//! is exercised without a LiveKit server — and so `tddy-daemon`'s `runtime` stays assembly: it builds the
//! supervisor and hands the task to its host, which starts it with the rest.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use tokio::sync::watch;
use tokio::task::JoinHandle;

use tddy_daemon_kernel::config::{DaemonConfig, LiveKitConfig};
use tddy_metrics::{JoinResult, LiveKitRoomKind};

/// Applies a new LiveKit configuration to the running common-room connection.
///
/// Injected so `daemon_config.DaemonConfigService` never learns how the connection is supervised
/// — and so a test can observe that a URL change actually reached it.
///
/// Declared here rather than beside that service because [`SupervisedCommonRoom`] is its one
/// implementation and the two are now in different crates: a trait owned by the wiring layer would
/// make this crate depend on it, closing the
/// `common_room_supervisor → daemon_config_service → livekit_peer_discovery` loop across a crate
/// boundary. The service re-exports it, so no caller's path changed.
pub trait CommonRoomSupervisor: Send + Sync + 'static {
    /// Disconnect the current common room, if any, and connect the one `livekit` describes.
    /// `None` leaves the daemon disconnected.
    fn reconfigure(&self, livekit: Option<LiveKitConfig>);
}

/// How long a departing RPC participant is given to leave its room before it is dropped where it
/// stands. It checks its shutdown flag between turns of its event loop (every 100 ms), so this is
/// two orders of magnitude of headroom — it exists so a participant wedged in a publish cannot hold
/// the next connection back for ever.
const PARTICIPANT_LEAVE_GRACE: Duration = Duration::from_secs(2);

/// A LiveKit block proven to name a room this daemon can join: the operator's switch on, and
/// server URL, API key, API secret and room name all present and non-blank.
///
/// Neither a switched-off block nor a partially configured one is a room, so neither ever becomes
/// one of these — which is what makes "connect to whatever the operator saved" a total function
/// rather than a runtime surprise.
#[derive(Clone, Debug)]
pub struct CommonRoomTarget {
    livekit: LiveKitConfig,
    url: String,
    api_key: String,
    api_secret: String,
    room: String,
}

impl CommonRoomTarget {
    /// The room `livekit` names, or `None` when it names no joinable one — because the operator
    /// switched the common room off, or because the block is incomplete.
    pub fn from_livekit(livekit: Option<&LiveKitConfig>) -> Option<Self> {
        if !LiveKitConfig::common_room_enabled(livekit) {
            return None;
        }
        let livekit = livekit?;
        let non_blank = |value: Option<&String>| {
            value
                .map(|s| s.trim())
                .filter(|s| !s.is_empty())
                .map(str::to_string)
        };
        Some(Self {
            url: non_blank(livekit.url.as_ref())?,
            api_key: non_blank(livekit.api_key.as_ref())?,
            api_secret: non_blank(livekit.api_secret.as_ref())?,
            room: non_blank(livekit.common_room.as_ref())?,
            livekit: livekit.clone(),
        })
    }

    /// The LiveKit server to join.
    pub fn url(&self) -> &str {
        &self.url
    }

    /// The room to join on it.
    pub fn room(&self) -> &str {
        &self.room
    }

    /// The API key a join token is minted with.
    pub fn api_key(&self) -> &str {
        &self.api_key
    }

    /// The API secret a join token is signed with.
    pub fn api_secret(&self) -> &str {
        &self.api_secret
    }

    /// The whole block, for the parts of the daemon that read more of it than the four connection
    /// strings — peer discovery reads the metadata publish budget from it, for one.
    pub fn livekit(&self) -> &LiveKitConfig {
        &self.livekit
    }
}

/// Brings up a common-room participant for a target.
///
/// The supervisor never learns what joining a room involves, which is what lets its lifecycle be
/// driven — and asserted on — without a LiveKit server.
#[async_trait]
pub trait CommonRoomConnector: Send + Sync + 'static {
    /// Join the room `target` names and start everything this daemon runs on it.
    async fn connect(&self, target: CommonRoomTarget) -> Box<dyn ConnectedCommonRoom>;
}

/// A common-room connection that is running.
#[async_trait]
pub trait ConnectedCommonRoom: Send + Sync {
    /// Leave the room and stop everything this connection started. The supervisor awaits this
    /// before it connects anything else, so a reconnect never has two participants claiming the
    /// same `daemon-{instance}` identity at once.
    async fn disconnect(self: Box<Self>);
}

/// The handle the rest of the daemon reconfigures the common room through.
///
/// Holding it is what keeps the connection alive: when the last handle is dropped — the daemon's
/// roster going away with it — the supervising task leaves the room and ends.
pub struct SupervisedCommonRoom {
    desired: watch::Sender<Option<CommonRoomTarget>>,
}

impl SupervisedCommonRoom {
    /// A supervisor whose connection starts as the room `livekit` names, or disconnected when it
    /// names none.
    pub fn new(livekit: Option<&LiveKitConfig>) -> Self {
        let (desired, _) = watch::channel(CommonRoomTarget::from_livekit(livekit));
        Self { desired }
    }

    /// The task that owns the connection, for the host to start. Nothing is joined until it runs.
    pub fn task(&self, connector: Arc<dyn CommonRoomConnector>) -> CommonRoomSupervisorTask {
        CommonRoomSupervisorTask {
            desired: self.desired.subscribe(),
            connector,
        }
    }
}

impl CommonRoomSupervisor for SupervisedCommonRoom {
    fn reconfigure(&self, livekit: Option<LiveKitConfig>) {
        let target = CommonRoomTarget::from_livekit(livekit.as_ref());
        // A daemon told not to join and a daemon that cannot are different operator problems, so
        // they read differently: the first is a decision, the second something to go and fix.
        if target.is_none() && livekit.is_some() {
            if LiveKitConfig::common_room_enabled(livekit.as_ref()) {
                log::warn!(
                    target: "tddy_daemon::common_room",
                    "the updated livekit block names no joinable common room (url, api_key, \
                     api_secret and common_room are all required) — this daemon will leave the \
                     room it is in and stay disconnected"
                );
            } else {
                log::info!(
                    target: "tddy_daemon::common_room",
                    "the common room is disabled (livekit.enabled is false) — this daemon will \
                     leave the room it is in and stay out of it until it is switched back on"
                );
            }
        }
        // The supervising task owns the teardown and the join; an RPC handler answering an operator
        // must not block on a LiveKit round-trip to do it.
        self.desired.send_replace(target);
    }
}

/// Owns the running common-room connection and reconciles it with the configured one.
pub struct CommonRoomSupervisorTask {
    desired: watch::Receiver<Option<CommonRoomTarget>>,
    connector: Arc<dyn CommonRoomConnector>,
}

impl CommonRoomSupervisorTask {
    /// Join the configured room, and rejoin whenever the configuration names a different one.
    /// Returns once the last [`SupervisedCommonRoom`] is dropped, leaving no connection behind.
    pub async fn run(mut self) {
        let mut connected: Option<Box<dyn ConnectedCommonRoom>> = None;
        loop {
            let target = self.desired.borrow_and_update().clone();

            // Down, then up — never the other way round. Whatever becomes of the new connection,
            // the daemon is not left on the room it was told to leave while reporting the one it
            // was told to join.
            if let Some(running) = connected.take() {
                running.disconnect().await;
            }
            match target {
                Some(target) => {
                    log::info!(
                        target: "tddy_daemon::common_room",
                        "joining common room {} at {}",
                        target.room(),
                        target.url()
                    );
                    connected = Some(self.connector.connect(target).await);
                }
                None => log::info!(
                    target: "tddy_daemon::common_room",
                    "no joinable common room is configured — this daemon stays disconnected"
                ),
            }

            if self.desired.changed().await.is_err() {
                break;
            }
        }
        // The daemon dropped its supervisor: it is shutting down, and its participants leave with it.
        if let Some(running) = connected {
            running.disconnect().await;
        }
    }
}

/// Peer discovery's shared handles: the registry the roster's eligible-daemon source reads, and the
/// room slot peer forwarding publishes through.
///
/// The same two live across every reconnect — the roster was built holding them, and a reconnect
/// that replaced them would leave every forwarding path pointing at a room nobody is in.
#[derive(Clone)]
pub struct PeerDiscoveryHandles {
    pub registry: Arc<crate::livekit_peer_discovery::peer_registry::CommonRoomPeerRegistry>,
    pub room_slot: Arc<tokio::sync::RwLock<Option<Arc<livekit::Room>>>>,
    /// What this daemon advertises as its signing identity, so peers can verify the session tokens
    /// it mints. Built by whoever owns the keypair and handed in, never derived here.
    pub signing_key: crate::livekit_peer_discovery::advertisement::AdvertisedSigningKey,
    /// LiveKit's entry on the integration status board, which the discovery loop reports on — the
    /// same entry the session-room plugin reports on, so the board has one LiveKit answer.
    pub status: tddy_daemon_extensions::IntegrationReporter,
    /// The codebase-connection watcher the discovery snapshots and the peer-call outcomes feed —
    /// `None` on a host that watches none (a daemon with no session-notification bus).
    pub codebase_watcher:
        Option<Arc<tddy_session_activity::codebase_connection::CodebaseConnectionWatcher>>,
    /// The daemon's metrics, when the runtime built a registry — reconnects, joins and the
    /// open-room count are counted only then.
    pub metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    /// The daemon's one open-rooms counter, shared with the session rooms so the
    /// `tddy_livekit_rooms_connected` gauge reads every room this daemon holds, not one surface's.
    pub open_rooms: Arc<crate::connection_counters::OpenRooms>,
}

/// The real thing: joins the common room as this daemon, serving its RPC roster and running peer
/// discovery.
pub struct DaemonCommonRoomConnector {
    /// Everything but the LiveKit block, which the target carries.
    config: DaemonConfig,
    /// The RPC roster served on the room.
    entries: Vec<tddy_rpc::ServiceEntry>,
    /// `None` when this daemon assembled no peer discovery — see [`Self::connect`].
    peer_discovery: Option<PeerDiscoveryHandles>,
    /// The daemon's metrics, when the runtime built a registry — the RPC participant's calls,
    /// joins and the open-room count are counted only then.
    metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    /// The daemon's one open-rooms counter, shared with the session rooms and the discovery
    /// side, so the gauge reads every room this daemon holds.
    open_rooms: Arc<crate::connection_counters::OpenRooms>,
}

impl DaemonCommonRoomConnector {
    pub fn new(
        config: DaemonConfig,
        entries: Vec<tddy_rpc::ServiceEntry>,
        peer_discovery: Option<PeerDiscoveryHandles>,
        metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
        open_rooms: Arc<crate::connection_counters::OpenRooms>,
    ) -> Self {
        Self {
            config,
            entries,
            peer_discovery,
            metrics,
            open_rooms,
        }
    }
}

/// One `ServiceEntry` per entry in `entries`, sharing the same service implementations: a roster is
/// a list of `Arc`s, and every transport it is served on needs its own list of them.
pub fn cloned_entries(entries: &[tddy_rpc::ServiceEntry]) -> Vec<tddy_rpc::ServiceEntry> {
    entries
        .iter()
        .map(|entry| tddy_rpc::ServiceEntry {
            name: entry.name,
            service: entry.service.clone(),
        })
        .collect()
}

#[async_trait]
impl CommonRoomConnector for DaemonCommonRoomConnector {
    async fn connect(&self, target: CommonRoomTarget) -> Box<dyn ConnectedCommonRoom> {
        // The block the supervisor was told to join, so discovery and the RPC participant reach the
        // same room. Every other field is the one this daemon started with — a change to any of
        // them is reported as restart-required rather than applied here.
        let mut config = self.config.clone();
        config.livekit = Some(target.livekit().clone());
        let config = Arc::new(config);

        let discovery = match &self.peer_discovery {
            Some(handles) => Some(
                crate::livekit_peer_discovery::discovery_loop::spawn_common_room_discovery_loop(
                    config.clone(),
                    handles.registry.clone(),
                    handles.room_slot.clone(),
                    handles.signing_key.clone(),
                    handles.status.clone(),
                    handles.codebase_watcher.clone(),
                    handles.metrics.clone(),
                ),
            ),
            None => {
                // TODO: discovery is assembled at startup; a daemon that gains a common room at runtime serves
                // its roster without discovering peers until it is restarted — reconnect TODO 2026-09-05.
                log::warn!(
                    target: "tddy_daemon::common_room",
                    "serving the RPC roster on common room {} with no peer discovery: the common \
                     room was configured after this daemon started, so discovery was never \
                     assembled. Restart it to discover the other daemons in the room.",
                    target.room()
                );
                None
            }
        };

        // The identity the roster is addressed at, unchanged across reconnects: it is derived from
        // this daemon's instance id, which a LiveKit edit does not touch. Peers that resolved it
        // before the reconnect still reach this daemon after it.
        let identity = tddy_daemon_kernel::peer_forwarding::daemon_rpc_identity(
            &tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(&config),
        );
        let token_generator = tddy_livekit::TokenGenerator::new(
            target.api_key().to_string(),
            target.api_secret().to_string(),
            target.room().to_string(),
            identity,
            Duration::from_secs(tddy_livekit::DEFAULT_LIVEKIT_JWT_TTL_SECS),
        );
        let shutdown = Arc::new(AtomicBool::new(false));
        let participant = tokio::spawn(serve_rpc_participant_until_shutdown(
            target.url().to_string(),
            target.room().to_string(),
            token_generator,
            cloned_entries(&self.entries),
            shutdown.clone(),
            target.livekit().ice_gathering,
            self.metrics.clone(),
            Some(Arc::clone(&self.open_rooms)),
        ));

        Box::new(RunningCommonRoom {
            participant: Some(participant),
            participant_shutdown: shutdown,
            discovery,
            peer_discovery: self.peer_discovery.clone(),
        })
    }
}

/// The first wait before rejoining a common room the RPC participant lost, and the wait after a
/// connection that did join and then ended: one second is long enough not to hammer a server that
/// just dropped this daemon, and short next to how long a remote client tolerates a silent host.
const REJOIN_BACKOFF_INITIAL: Duration = Duration::from_secs(1);

/// The longest wait between two attempts to rejoin. Join failures double the wait up to this, so a
/// server that is down for hours costs one attempt every half minute rather than a tight loop, and
/// a server that comes back is rejoined within half a minute.
const REJOIN_BACKOFF_MAX: Duration = Duration::from_secs(30);

/// How often a backoff wait looks at the shutdown flag — the same cadence the serve loop checks it
/// at, so a departing participant leaves well inside [`PARTICIPANT_LEAVE_GRACE`] whichever of the
/// two it is in.
const SHUTDOWN_POLL_INTERVAL: Duration = Duration::from_millis(100);

/// The wait before the next attempt to rejoin, growing while joins keep failing.
#[derive(Debug)]
struct RejoinBackoff {
    next: Duration,
}

impl RejoinBackoff {
    fn new() -> Self {
        Self {
            next: REJOIN_BACKOFF_INITIAL,
        }
    }

    /// The wait after a failed join: the current one, doubling the next up to
    /// [`REJOIN_BACKOFF_MAX`].
    fn after_a_failed_join(&mut self) -> Duration {
        let wait = self.next;
        self.next = (self.next * 2).min(REJOIN_BACKOFF_MAX);
        wait
    }

    /// The wait after a connection that joined and then ended: the server was reachable, so the
    /// growth a run of failed joins built up no longer describes it.
    fn after_a_lost_connection(&mut self) -> Duration {
        self.next = REJOIN_BACKOFF_INITIAL;
        self.after_a_failed_join()
    }
}

/// Sleep for `wait`, or less if `shutdown` is set first. Returns whether shutdown was requested.
async fn wait_unless_shutdown(wait: Duration, shutdown: &AtomicBool) -> bool {
    let deadline = tokio::time::Instant::now() + wait;
    loop {
        if shutdown.load(Ordering::Relaxed) {
            return true;
        }
        let now = tokio::time::Instant::now();
        if now >= deadline {
            return false;
        }
        tokio::time::sleep((deadline - now).min(SHUTDOWN_POLL_INTERVAL)).await;
    }
}

/// Serve the RPC roster in `room` as this daemon's RPC participant until `shutdown` is set,
/// rejoining whenever the connection ends or a join fails.
///
/// A LiveKit connection ends on its own more often than the daemon asks it to: the SDK gives up
/// reconnecting after a long enough network outage, and the server removes participants. Nothing
/// below this rejoins — [`tddy_livekit::JoinedParticipant::serve`] returns when its connection ends
/// and leaves saying so to its caller — while the discovery loop *does* reconnect for ever, so
/// without this loop the daemon would stay advertised in the room with nobody there to answer the
/// RPCs its advertisement invites.
///
/// The loop lives here rather than in `tddy-livekit` so the supervisor's down-then-up rule holds
/// unchanged: this task is the one participant claiming `daemon-{instance}`, it runs one connection
/// at a time, and [`RunningCommonRoom::disconnect`] stopping it stops every rejoin with it. The
/// identity is fixed by `token_generator`, which mints a fresh token for every attempt.
// The two counting handles are arguments like the rest; the crate's own `LiveKitParticipant::join`
// carries the same allowance.
#[allow(clippy::too_many_arguments)]
async fn serve_rpc_participant_until_shutdown(
    url: String,
    room: String,
    token_generator: tddy_livekit::TokenGenerator,
    entries: Vec<tddy_rpc::ServiceEntry>,
    shutdown: Arc<AtomicBool>,
    ice_gathering: tddy_daemon_kernel::config::IceGathering,
    metrics: Option<Arc<tddy_metrics::DaemonMetrics>>,
    open_rooms: Option<Arc<crate::connection_counters::OpenRooms>>,
) {
    let mut backoff = RejoinBackoff::new();
    loop {
        // A roster per connection: joining consumes the service it serves, and every one is a list
        // of the same `Arc`ed implementations. Instrumented when the runtime built a registry, so
        // the calls this room serves are counted under the `livekit` listener.
        let multi = tddy_rpc::MultiRpcService::new(cloned_entries(&entries));
        let roster: Arc<dyn tddy_rpc::RpcService> = match &metrics {
            Some(metrics) => Arc::new(tddy_rpc::InstrumentedRpcService::new(
                multi,
                Arc::clone(metrics),
                tddy_metrics::listeners::LIVEKIT_ROSTER,
            )),
            None => Arc::new(multi),
        };
        let joined = tddy_livekit::LiveKitParticipant::join(
            &url,
            &token_generator,
            roster,
            tddy_livekit::tddy_room_options(crate::ice_gathering_policy(ice_gathering)),
            None,
            None,
            None,
        )
        .await;
        let wait = match joined {
            Ok(joined) => {
                if let Some(metrics) = &metrics {
                    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Joined);
                }
                // This connection is the daemon's presence in the common room; the guard's drop
                // (connection ended, or shutdown) takes the room back out of the count.
                let _open_room = open_rooms.as_ref().map(|rooms| rooms.opened());
                joined.serve(shutdown.clone()).await;
                if shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let wait = backoff.after_a_lost_connection();
                log::warn!(
                    target: "tddy_daemon::common_room",
                    "the RPC participant lost common room {room} at {url} — rejoining in {wait:?}"
                );
                wait
            }
            Err(e) => {
                if let Some(metrics) = &metrics {
                    metrics.livekit_join(LiveKitRoomKind::Common, JoinResult::Failed);
                }
                if shutdown.load(Ordering::Relaxed) {
                    return;
                }
                let wait = backoff.after_a_failed_join();
                log::warn!(
                    target: "tddy_daemon::common_room",
                    "the RPC participant could not join common room {room} at {url}: {e:#} — \
                     retrying in {wait:?}"
                );
                wait
            }
        };
        if wait_unless_shutdown(wait, &shutdown).await {
            return;
        }
        log::info!(
            target: "tddy_daemon::common_room",
            "the RPC participant is rejoining common room {room} at {url}"
        );
    }
}

/// This daemon's live presence in a common room: the RPC participant, the discovery loop, and the
/// handles they fill.
struct RunningCommonRoom {
    /// `Option`s so `disconnect` can take them while `Drop` still owns the struct.
    participant: Option<JoinHandle<()>>,
    participant_shutdown: Arc<AtomicBool>,
    discovery: Option<JoinHandle<()>>,
    peer_discovery: Option<PeerDiscoveryHandles>,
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

#[cfg(test)]
mod tests {
    use super::*;

    use rstest::rstest;
    use tokio::sync::mpsc;
    use tokio::time::timeout;

    /// How long a test waits for the supervisor to act. It is a bound, not a duration: the
    /// supervisor's steps are awaited signals, and this exists so a failure says what never
    /// happened instead of hanging.
    const A_BOUNDED_WAIT: Duration = Duration::from_secs(2);

    const LOBBY_A: &str = "ws://lobby-a.example:7880";
    const LOBBY_B: &str = "ws://lobby-b.example:7880";
    const LOBBY_C: &str = "ws://lobby-c.example:7880";
    const THE_LOBBY: &str = "tddy-lobby";

    /// What the supervisor did to this daemon's presence in a common room.
    #[derive(Debug, PartialEq, Eq)]
    enum RoomLifecycle {
        Joined(String),
        Left(String),
    }

    /// A common room as the daemon is present in it: a server and a room on it are together the
    /// connection, so a change to either is a different room to be in.
    fn the_room(url: &str, room: &str) -> String {
        format!("{url}/{room}")
    }

    struct LiveKitBlockBuilder {
        livekit: LiveKitConfig,
    }

    /// A LiveKit block naming a joinable common room.
    fn a_livekit_block() -> LiveKitBlockBuilder {
        LiveKitBlockBuilder {
            livekit: LiveKitConfig {
                // The fixture is a deployment the operator switched *on*. The flag defaults to off,
                // so a block that did not say so would name no room and every scenario below would
                // be asserting the disabled path by accident.
                enabled: true,
                url: Some(LOBBY_A.to_string()),
                api_key: Some("devkey".to_string()),
                api_secret: Some("the-secret".to_string()),
                common_room: Some(THE_LOBBY.to_string()),
                ..Default::default()
            },
        }
    }

    impl LiveKitBlockBuilder {
        fn with_url(mut self, url: &str) -> Self {
            self.livekit.url = Some(url.to_string());
            self
        }

        fn with_room(mut self, room: &str) -> Self {
            self.livekit.common_room = Some(room.to_string());
            self
        }

        fn with_no_url(mut self) -> Self {
            self.livekit.url = None;
            self
        }

        fn with_no_api_key(mut self) -> Self {
            self.livekit.api_key = None;
            self
        }

        fn with_no_api_secret(mut self) -> Self {
            self.livekit.api_secret = None;
            self
        }

        fn with_no_room(mut self) -> Self {
            self.livekit.common_room = None;
            self
        }

        fn with_a_blank_room(mut self) -> Self {
            self.livekit.common_room = Some("   ".to_string());
            self
        }

        /// The operator's switch turned off, with every credential left in place.
        fn switched_off(mut self) -> Self {
            self.livekit.enabled = false;
            self
        }

        fn build(self) -> LiveKitConfig {
            self.livekit
        }
    }

    /// A common room that records this daemon's comings and goings instead of joining LiveKit.
    struct RecordingRooms {
        lifecycle: mpsc::UnboundedSender<RoomLifecycle>,
    }

    #[async_trait]
    impl CommonRoomConnector for RecordingRooms {
        async fn connect(&self, target: CommonRoomTarget) -> Box<dyn ConnectedCommonRoom> {
            let room = the_room(target.url(), target.room());
            self.lifecycle
                .send(RoomLifecycle::Joined(room.clone()))
                .expect("the test stopped watching the common room");
            Box::new(RecordedRoom {
                room,
                lifecycle: self.lifecycle.clone(),
            })
        }
    }

    struct RecordedRoom {
        room: String,
        lifecycle: mpsc::UnboundedSender<RoomLifecycle>,
    }

    #[async_trait]
    impl ConnectedCommonRoom for RecordedRoom {
        async fn disconnect(self: Box<Self>) {
            self.lifecycle
                .send(RoomLifecycle::Left(self.room))
                .expect("the test stopped watching the common room");
        }
    }

    /// A supervisor with its task already running, and the room lifecycle it drives.
    struct SupervisedDaemon {
        supervisor: Option<SupervisedCommonRoom>,
        lifecycle: mpsc::UnboundedReceiver<RoomLifecycle>,
        task: JoinHandle<()>,
    }

    fn a_daemon_supervising(livekit: Option<LiveKitConfig>) -> SupervisedDaemon {
        let (sender, lifecycle) = mpsc::unbounded_channel();
        let supervisor = SupervisedCommonRoom::new(livekit.as_ref());
        let task = tokio::spawn(
            supervisor
                .task(Arc::new(RecordingRooms { lifecycle: sender }))
                .run(),
        );
        SupervisedDaemon {
            supervisor: Some(supervisor),
            lifecycle,
            task,
        }
    }

    impl SupervisedDaemon {
        fn reconfigure(&self, livekit: Option<LiveKitConfig>) {
            self.supervisor
                .as_ref()
                .expect("this daemon has already dropped its supervisor")
                .reconfigure(livekit);
        }

        /// The next thing the supervisor did to the common room.
        async fn next_room_lifecycle(&mut self) -> RoomLifecycle {
            timeout(A_BOUNDED_WAIT, self.lifecycle.recv())
                .await
                .expect("the supervisor did nothing to the common room")
                .expect("the supervisor ended without touching the common room again")
        }

        /// The supervisor doing nothing to the common room for a bounded wait.
        ///
        /// The counterpart to [`next_room_lifecycle`], and the only honest way to assert a daemon
        /// stayed out of a room: reading a counter or a status immediately after a reconfiguration
        /// would pass simply because the join had not finished yet.
        async fn stays_out_of_every_room(&mut self) {
            let lifecycle = timeout(A_BOUNDED_WAIT, self.lifecycle.recv()).await;
            assert!(
                lifecycle.is_err(),
                "expected the supervisor to touch no common room, but it did: {:?}",
                lifecycle.expect("the wait was not a timeout")
            );
        }

        /// This daemon shutting down: the roster holding the supervisor goes away.
        fn drop_the_supervisor(&mut self) {
            self.supervisor = None;
        }

        async fn await_the_supervisor_task(self) {
            timeout(A_BOUNDED_WAIT, self.task)
                .await
                .expect("the supervising task never ended")
                .expect("the supervising task panicked");
        }
    }

    #[tokio::test]
    async fn joins_the_common_room_the_configuration_names_when_the_daemon_starts() {
        // Given a daemon configured for one common room
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));

        // When its supervisor runs
        // Then it joins that room
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );
    }

    #[tokio::test]
    async fn replaces_the_running_connection_when_the_livekit_url_changes() {
        // Given a daemon in one common room
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );

        // When it is reconfigured onto another server
        daemon.reconfigure(Some(a_livekit_block().with_url(LOBBY_B).build()));

        // Then it leaves the room it was in before it joins the one it was given
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, THE_LOBBY))
        );
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_B, THE_LOBBY))
        );
    }

    #[tokio::test]
    async fn rejoins_the_same_server_under_the_new_name_when_only_the_room_changes() {
        // Given a daemon in one common room
        let mut daemon = a_daemon_supervising(Some(
            a_livekit_block()
                .with_url(LOBBY_A)
                .with_room("the-old-lobby")
                .build(),
        ));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, "the-old-lobby"))
        );

        // When it is reconfigured onto a different room on the same server
        daemon.reconfigure(Some(
            a_livekit_block()
                .with_url(LOBBY_A)
                .with_room("the-new-lobby")
                .build(),
        ));

        // Then the connection is replaced, not left addressing the room it no longer serves
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, "the-old-lobby"))
        );
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, "the-new-lobby"))
        );
    }

    #[rstest]
    #[case::the_livekit_block_is_removed(None)]
    #[case::the_livekit_block_names_no_server(Some(a_livekit_block().with_no_url().build()))]
    #[case::the_livekit_block_names_no_room(Some(a_livekit_block().with_no_room().build()))]
    #[case::the_livekit_block_carries_no_credentials(Some(a_livekit_block().with_no_api_key().build()))]
    #[tokio::test]
    async fn leaves_the_daemon_disconnected_rather_than_on_the_room_it_was_told_to_leave(
        #[case] unjoinable: Option<LiveKitConfig>,
    ) {
        // Given a daemon in one common room
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );

        // When it is reconfigured with something it cannot join
        daemon.reconfigure(unjoinable);

        // Then it leaves the room it was in, and the next thing that happens to it is the join a
        // later, joinable configuration asks for — nothing was left running in between
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, THE_LOBBY))
        );
        daemon.reconfigure(Some(a_livekit_block().with_url(LOBBY_C).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_C, THE_LOBBY))
        );
    }

    #[tokio::test]
    async fn joins_nothing_when_the_daemon_starts_without_a_joinable_common_room() {
        // Given a daemon with no LiveKit block
        let mut daemon = a_daemon_supervising(None);

        // When it is later given one
        daemon.reconfigure(Some(a_livekit_block().with_url(LOBBY_B).build()));

        // Then that is the first room it joins — it was in none before
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_B, THE_LOBBY))
        );
    }

    #[tokio::test]
    async fn leaves_the_common_room_when_the_daemon_drops_its_supervisor() {
        // Given a daemon in a common room
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );

        // When the daemon shuts down
        daemon.drop_the_supervisor();

        // Then it leaves the room, and the task that owned it ends
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, THE_LOBBY))
        );
        daemon.await_the_supervisor_task().await;
    }

    #[test]
    fn takes_the_four_connection_strings_from_a_complete_livekit_block() {
        // Given a complete LiveKit block
        let livekit = a_livekit_block()
            .with_url(LOBBY_A)
            .with_room(THE_LOBBY)
            .build();

        // When the room it names is resolved
        let target = CommonRoomTarget::from_livekit(Some(&livekit))
            .expect("a complete livekit block named no room to join");

        // Then it carries what a join needs
        assert_eq!(
            (
                target.url(),
                target.api_key(),
                target.api_secret(),
                target.room()
            ),
            (LOBBY_A, "devkey", "the-secret", THE_LOBBY)
        );
    }

    #[rstest]
    #[case::no_livekit_block(None)]
    #[case::no_url(Some(a_livekit_block().with_no_url().build()))]
    #[case::no_api_key(Some(a_livekit_block().with_no_api_key().build()))]
    #[case::no_api_secret(Some(a_livekit_block().with_no_api_secret().build()))]
    #[case::no_room(Some(a_livekit_block().with_no_room().build()))]
    #[case::a_blank_room(Some(a_livekit_block().with_a_blank_room().build()))]
    fn names_no_room_to_join_when_the_livekit_block_is_incomplete(
        #[case] livekit: Option<LiveKitConfig>,
    ) {
        // When the room an incomplete block names is resolved
        let target = CommonRoomTarget::from_livekit(livekit.as_ref());

        // Then there is none: a partially configured block is not a room
        assert!(
            target.is_none(),
            "an incomplete livekit block was treated as a joinable room"
        );
    }

    // -----------------------------------------------------------------------
    // The operator's switch. Distinct from an incomplete block throughout: a daemon told not to
    // join and a daemon that cannot are different operator problems.
    // -----------------------------------------------------------------------

    #[test]
    fn names_no_room_to_join_when_the_operator_switched_the_common_room_off() {
        // Given a block naming a server, credentials and a room — and switched off
        let livekit = a_livekit_block().switched_off().build();

        // When the room it names is resolved
        let target = CommonRoomTarget::from_livekit(Some(&livekit));

        // Then there is none. Every credential is present; the operator simply said no.
        assert!(
            target.is_none(),
            "a switched-off livekit block was treated as a joinable room"
        );
    }

    #[tokio::test]
    async fn joins_no_common_room_when_the_daemon_starts_with_the_switch_off() {
        // Given a daemon holding a complete but switched-off LiveKit block
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().switched_off().build()));

        // When it is left to run

        // Then it joins nothing at all, despite holding the credentials for a room the whole time
        daemon.stays_out_of_every_room().await;
    }

    #[tokio::test]
    async fn leaves_the_common_room_when_the_operator_switches_it_off() {
        // Given a daemon in its common room
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );

        // When the operator switches LiveKit off, changing nothing else
        daemon.reconfigure(Some(
            a_livekit_block().with_url(LOBBY_A).switched_off().build(),
        ));

        // Then it leaves. Saving the toggle has to disconnect a live room, or "off" would be a
        // statement the daemon makes and does not act on until its next restart.
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, THE_LOBBY))
        );
    }

    #[tokio::test]
    async fn stays_out_of_the_common_room_after_the_operator_switches_it_off() {
        // Given a daemon that has just been switched off while in its common room
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );
        daemon.reconfigure(Some(
            a_livekit_block().with_url(LOBBY_A).switched_off().build(),
        ));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, THE_LOBBY))
        );

        // When it is left to run

        // Then it does not go back in. A block that still names a joinable room is what a
        // reconnect would rebuild from, so leaving and rejoining is the failure this rules out —
        // and it looks identical to a working disable if only the leave is asserted.
        daemon.stays_out_of_every_room().await;
    }

    #[tokio::test]
    async fn rejoins_the_same_common_room_when_the_operator_switches_it_back_on() {
        // Given a daemon whose common room the operator has just switched off
        let mut daemon = a_daemon_supervising(Some(a_livekit_block().with_url(LOBBY_A).build()));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );
        daemon.reconfigure(Some(
            a_livekit_block().with_url(LOBBY_A).switched_off().build(),
        ));
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Left(the_room(LOBBY_A, THE_LOBBY))
        );

        // When it is switched back on
        daemon.reconfigure(Some(a_livekit_block().with_url(LOBBY_A).build()));

        // Then it rejoins the room it always had the credentials for, without a restart
        assert_eq!(
            daemon.next_room_lifecycle().await,
            RoomLifecycle::Joined(the_room(LOBBY_A, THE_LOBBY))
        );
    }

    #[tokio::test]
    async fn a_shutdown_ends_a_rejoin_backoff_well_inside_the_leave_grace() {
        // Given an RPC participant waiting out the longest backoff before it rejoins
        let shutdown = Arc::new(AtomicBool::new(false));
        let waiting = tokio::spawn({
            let shutdown = shutdown.clone();
            async move { wait_unless_shutdown(REJOIN_BACKOFF_MAX, &shutdown).await }
        });

        // When the daemon asks it to leave
        shutdown.store(true, Ordering::Relaxed);

        // Then it stops waiting at once, reporting that it was asked to, instead of rejoining
        let asked_to_leave = timeout(PARTICIPANT_LEAVE_GRACE / 2, waiting)
            .await
            .expect("the backoff ignored the shutdown flag")
            .expect("the backoff wait panicked");
        assert!(asked_to_leave);
    }

    #[tokio::test]
    async fn a_backoff_nobody_interrupts_runs_its_course() {
        // Given no shutdown
        let shutdown = AtomicBool::new(false);

        // When a short backoff is waited out
        // Then it reports that the participant should rejoin
        assert!(!wait_unless_shutdown(Duration::from_millis(10), &shutdown).await);
    }

    #[test]
    fn failed_joins_back_off_up_to_the_cap_and_a_lost_connection_starts_again() {
        // Given a participant whose joins keep failing
        let mut backoff = RejoinBackoff::new();
        let waits: Vec<Duration> = (0..8).map(|_| backoff.after_a_failed_join()).collect();

        // Then each wait doubles the last, never past the cap
        assert_eq!(
            waits,
            [1, 2, 4, 8, 16, 30, 30, 30]
                .map(Duration::from_secs)
                .to_vec()
        );

        // And once a join succeeds and that connection is lost, the wait starts from the beginning
        assert_eq!(backoff.after_a_lost_connection(), REJOIN_BACKOFF_INITIAL);
        assert_eq!(backoff.after_a_failed_join(), REJOIN_BACKOFF_INITIAL * 2);
    }
}

#[cfg(test)]
mod running_room_drop_tests {
    use super::RunningCommonRoom;
    use std::sync::atomic::{AtomicBool, Ordering};
    use std::sync::Arc;
    use std::time::Duration;

    /// Set when the task holding it is dropped — that is, when the task ends or is aborted.
    struct Ended(Arc<AtomicBool>);

    impl Drop for Ended {
        fn drop(&mut self) {
            self.0.store(true, Ordering::SeqCst);
        }
    }

    fn a_task_that_never_ends(ended: &Arc<AtomicBool>) -> tokio::task::JoinHandle<()> {
        let guard = Ended(Arc::clone(ended));
        tokio::spawn(async move {
            let _guard = guard;
            std::future::pending::<()>().await;
        })
    }

    #[tokio::test]
    async fn dropping_a_running_common_room_stops_its_discovery_and_participant_tasks() {
        // Given a running common room whose tasks would run for ever
        let participant_ended = Arc::new(AtomicBool::new(false));
        let discovery_ended = Arc::new(AtomicBool::new(false));
        let running = RunningCommonRoom {
            participant: Some(a_task_that_never_ends(&participant_ended)),
            participant_shutdown: Arc::new(AtomicBool::new(false)),
            discovery: Some(a_task_that_never_ends(&discovery_ended)),
            peer_discovery: None,
        };

        // When it is dropped without `disconnect` (Desktop quitting)
        drop(running);
        tokio::time::sleep(Duration::from_millis(20)).await;

        // Then
        assert_eq!(
            (
                participant_ended.load(Ordering::SeqCst),
                discovery_ended.load(Ordering::SeqCst)
            ),
            (true, true)
        );
    }
}
