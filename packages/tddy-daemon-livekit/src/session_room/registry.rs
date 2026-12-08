mod opening;

use crate::session_room::checkout_measurement::MeasuredWorktree;
use crate::session_room::delta_store::SessionDeltaStore;
use crate::session_room::git_diff::room_metadata_json;
use crate::session_room::poll::unix_ms;
use crate::session_room::remote_checkout::LiveKitCredentials;
use crate::session_room::wip_ref::{delete_wip_ref, wip_ref_name};
use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;
use tddy_daemon_extensions::split_rooms::RemoteSnapshotSource;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_daemon_kernel::peer_forwarding::session_room_name;
use tddy_livekit::{
    BroadcastPublisher, JoinedParticipant, LiveKitParticipant, RoomMetadataClient, RpcService,
    TokenGenerator,
};
use tddy_metrics::DaemonMetrics;
use tddy_rpc::Status;

use crate::session_room::same_worktree;
use crate::session_room::SESSION_ROOM_TOKEN_TTL;

/// This daemon, as configured, in its capacity as a host of session rooms.
///
/// One parameter rather than three because they are one fact, and because the registry is what
/// keeps a room open after the response that announced it has gone out.
pub struct DaemonRoomHosting<'a> {
    pub config: &'a DaemonConfig,
    /// This daemon's instance id: a room's RPC surface is served on `daemon-{instance_id}`, the
    /// same identity it answers on in the common room, so a caller addresses one daemon by one name
    /// wherever it meets it.
    pub instance_id: &'a str,
    pub rooms: &'a SessionRoomRegistry,
}

impl<'a> DaemonRoomHosting<'a> {
    /// This daemon hosting the room of one particular checkout. The overlap between the two lives
    /// here, so a caller naming a checkout cannot accidentally describe a different daemon than the
    /// registry it opens the room in belongs to.
    pub fn for_worktree(
        &self,
        codebase_session_id: &'a str,
        worktree_root: &'a Path,
        session_dir: &'a Path,
    ) -> SessionRoomHosting<'a> {
        SessionRoomHosting {
            config: self.config,
            instance_id: self.instance_id,
            codebase_session_id,
            worktree_root: Some(worktree_root),
            session_dir,
        }
    }

    /// This daemon hosting the room of a session whose checkout is on another daemon.
    ///
    /// The room is still this daemon's — it runs the agent — so everything but the measurement is
    /// identical to [`Self::for_worktree`]. There is no local path to record, which is exactly why
    /// `worktree_root` is optional.
    pub fn for_remote_worktree(
        &self,
        session_id: &'a str,
        session_dir: &'a Path,
    ) -> SessionRoomHosting<'a> {
        SessionRoomHosting {
            config: self.config,
            instance_id: self.instance_id,
            codebase_session_id: session_id,
            worktree_root: None,
            session_dir,
        }
    }
}

/// The checkout a room is being opened for, and the daemon opening it. Built by
/// [`DaemonRoomHosting::for_worktree`].
pub struct SessionRoomHosting<'a> {
    pub config: &'a DaemonConfig,
    /// See [`DaemonRoomHosting::instance_id`].
    pub instance_id: &'a str,
    /// The session that owns the checkout — the room's name is derived from it.
    pub codebase_session_id: &'a str,
    /// The checkout on *this* host, when there is one. `None` under split placement, where the
    /// files live on the codebase daemon and this daemon reaches them by asking. Only logging and
    /// `close_for_worktree` read it, so a remote room simply never matches a local path — which is
    /// correct: no local path names it.
    pub worktree_root: Option<&'a Path>,
    /// The session directory, read for the attachments the room advertises in its metadata.
    pub session_dir: &'a Path,
}

/// What makes a session's terminal drivable over LiveKit, named here so [`SessionRoomRegistry`] can
/// establish it in the same breath as the room without knowing what a PTY is.
///
/// The room and the terminal bridge are two participants serving one session, and they are wanted
/// at the same moment: when something reaches that session *over LiveKit*. The desktop's own host
/// is reached over IPC and needs neither, which is why neither is created when a session starts.
#[async_trait::async_trait]
pub trait SessionTerminalBridge: Send + Sync {
    /// Put a participant serving `session_id`'s terminal into the room a remote client drives it
    /// from, unless one is already there or this session has no terminal to bridge.
    ///
    /// A session with no terminal is not a failure — not every session type has one, and the room
    /// is not the terminal's to refuse. A session that has one and could not be bridged is.
    async fn bridge(&self, session_id: &str) -> Result<(), Status>;
}

/// Which stage of opening a session's room failed.
///
/// The LiveKit server's reachability is a fact about the integration; the rest — the session's
/// services, its checkout, its terminal — is a fact about the session. A caller that reports on
/// the integration needs the first kind alone, so the two are told apart where they happen rather
/// than recovered from a message.
#[derive(Debug)]
pub enum RoomOpenFailure {
    /// Creating the room on the LiveKit server, or joining it, failed.
    Server(Status),
    /// Everything else: the services the room serves, the checkout it describes, the terminal
    /// bridged into it, the session going away while it opened.
    Elsewhere(Status),
}

impl RoomOpenFailure {
    pub fn into_status(self) -> Status {
        match self {
            Self::Server(status) | Self::Elsewhere(status) => status,
        }
    }
}

/// The live rooms this daemon hosts, keyed by the session that owns each checkout.
///
/// Owns the joined participant: a `LiveKitParticipant` that is dropped leaves the room, so a room
/// whose handle lived only as long as `StartSession` would be empty by the time the agent arrived.
///
/// TODO(session-room): re-open the rooms of surviving workspace sessions at daemon startup. The
/// registry is built empty, so a daemon restart leaves an existing checkout's room without its
/// host — and a split agent resumed against it would find no `daemon-{instance_id}` to call.
#[derive(Default)]
pub struct SessionRoomRegistry {
    rooms: Mutex<HashMap<String, SessionRoomTask>>,
    /// One opening at a time per session, for [`SessionRoomRegistry::ensure_open`].
    ///
    /// A lock rather than a lookup, because "is this session's room open?" followed by "open it" is
    /// two steps and the answer can change between them. Two clients connecting to the same session
    /// at once would each find no room, each create one, and each join it as
    /// `daemon-{instance_id}` — and LiveKit resolves a second participant under an identity that is
    /// already present by disconnecting the first, so the room the winner registered would be
    /// served by a connection the loser had already been dropped from.
    ///
    /// `tokio::sync::Mutex` rather than `std`: the section it guards creates a room and joins it,
    /// both `await`s.
    openings: Mutex<HashMap<String, Arc<tokio::sync::Mutex<()>>>>,
    pub(crate) agents_outbox: std::sync::OnceLock<Arc<crate::room_outbox::RoomOutbox>>,
    /// The daemon's metrics, when the runtime built a registry — publish failures and the room
    /// count are counted only then. Installed by the composition root; a registry built without
    /// it (tests, a daemon with no metrics) counts nothing.
    metrics: Option<Arc<DaemonMetrics>>,
    /// The daemon's one open-rooms counter, shared with the common room's surfaces so the
    /// `tddy_livekit_rooms_connected` gauge reads every room this daemon holds.
    open_rooms: Option<Arc<crate::connection_counters::OpenRooms>>,
}

/// Whether a session's WIP ref has been released, shared between the tick that publishes it and the
/// close that deletes it.
///
/// A lock rather than a flag, and held across the git call on both sides, because the two orderings
/// are not equally survivable. A tick that was already measuring when its room closed would
/// otherwise publish the ref *after* the release deleted it — and nothing would ever delete it
/// again, pinning a whole worktree of blobs in the repository every checkout of the project shares.
/// Holding the lock makes the two whole operations interleave: a tick that finds it released
/// publishes nothing, and a release that finds a publish in flight waits for it and then deletes
/// what it wrote.
pub(super) type WipRefRelease = Arc<Mutex<bool>>;

/// [`WipRefRelease`], taking a poisoned lock's contents rather than panicking: what it guards is one
/// `bool`, so a thread that panicked while holding it left nothing to be inconsistent about — and a
/// room whose ref could no longer be released would leak exactly what the lock exists to prevent.
pub(super) fn lock_wip_ref(released: &WipRefRelease) -> MutexGuard<'_, bool> {
    released.lock().unwrap_or_else(|e| e.into_inner())
}

/// One hosted room: the task serving RPC in it, and the task measuring the checkout it describes.
struct SessionRoomTask {
    /// The checkout this room describes. Kept so a caller holding only a path — `RemoveWorktree`,
    /// which never learns a session id — can close the room before the directory goes.
    /// The local checkout this room measures, when there is one; `None` under split placement.
    worktree_root: Option<PathBuf>,
    /// The ring of tick deltas this room's poll loop records into and its RPC surface serves slices
    /// of. Held here rather than by either of them, because they are two tasks and one ring: the
    /// loop writes it, `ReportAgentActivity` attributes calls into it, and
    /// `StreamAgentActivityDelta` reads it — all found by the same session id.
    deltas: Arc<Mutex<SessionDeltaStore>>,
    /// Where this room's `session.activity` records go out. An `Arc` because the publisher is not
    /// clonable and a broadcast is made from an RPC handler that holds the registry, not from the
    /// task that took it.
    activity: Arc<BroadcastPublisher>,
    /// Where this room's `session.agents` snapshots go out. Taken here for the same reason
    /// `activity` is — the publisher has to be built on the connection before it is consumed by the
    /// serving task — but published from the roster's own handlers rather than from the poll loop:
    /// a roster changes when an operator attaches an agent, not on a timer.
    agents: Arc<BroadcastPublisher>,
    /// Whether this session's WIP ref has been released. See [`WipRefRelease`].
    wip_ref_released: WipRefRelease,
    serve: tokio::task::JoinHandle<()>,
    poll: tokio::task::JoinHandle<()>,
    /// Set when hosting ends, by whichever side ended it. The poll loop reads it so it stops
    /// measuring a checkout it can no longer broadcast about, and the serving task reads it to tell
    /// "the operator closed this room" from "this daemon fell out of it".
    stopped: Arc<AtomicBool>,
    /// This room's place in the daemon's `tddy_livekit_rooms_connected` count, held until the
    /// hosting ends.
    _open_room: Option<crate::connection_counters::OpenRoom>,
}

impl Drop for SessionRoomTask {
    /// Stop hosting. Aborting the serving task drops the `LiveKitParticipant` it owns, and with it
    /// the `Room` — which is what actually takes this daemon out of the room.
    ///
    /// In `Drop` rather than in a method, because everything that ends a room's life ends by
    /// dropping this: `close`, a replacement under the same session id, and the registry itself
    /// going away. A task pair that outlived its entry would hold a LiveKit connection open and
    /// keep shelling out to git for a session nothing points at any more.
    fn drop(&mut self) {
        self.stopped.store(true, Ordering::Relaxed);
        self.serve.abort();
        self.poll.abort();
    }
}

impl SessionRoomRegistry {
    pub fn new() -> Self {
        Self::default()
    }

    /// Count this registry's publish failures and hosted rooms on the daemon's metrics, with
    /// `open_rooms` the one counter the daemon's other LiveKit surfaces share.
    pub fn with_metrics(
        mut self,
        metrics: Arc<DaemonMetrics>,
        open_rooms: Arc<crate::connection_counters::OpenRooms>,
    ) -> Self {
        self.metrics = Some(metrics);
        self.open_rooms = Some(open_rooms);
        self
    }

    /// The ring of tick deltas of the room hosted for `codebase_session_id`, or `None` when this
    /// daemon hosts none.
    ///
    /// `None` rather than an empty ring, because the two are different answers: an empty ring
    /// reports every call as unknown — a defect on one side or the other — where "no room here"
    /// is the fact, and the only one a caller can route on.
    pub fn delta_store(&self, codebase_session_id: &str) -> Option<Arc<Mutex<SessionDeltaStore>>> {
        self.lock_rooms()
            .get(codebase_session_id)
            .map(|room| Arc::clone(&room.deltas))
    }

    /// Where a session's activity records are broadcast, or `None` when this daemon hosts no room
    /// for it — which is ordinary: a record is persisted whether or not there is a room to carry it,
    /// and a session whose agent runs on another daemon has its room over there.
    pub fn activity_publisher(&self, codebase_session_id: &str) -> Option<Arc<BroadcastPublisher>> {
        self.lock_rooms()
            .get(codebase_session_id)
            .map(|room| Arc::clone(&room.activity))
    }

    /// Where a session's roster snapshots are broadcast, or `None` when this daemon hosts no room
    /// for it.
    ///
    /// `None` is ordinary and is not an error: a roster is persisted and served over
    /// `ListSessionAgents`/`StreamSessionAgents` whether or not a room is open to carry it, and a
    /// daemon with no LiveKit credentials hosts no rooms at all.
    pub fn agents_publisher(&self, session_id: &str) -> Option<Arc<BroadcastPublisher>> {
        self.lock_rooms()
            .get(session_id)
            .map(|room| Arc::clone(&room.agents))
    }

    /// Whether this daemon currently hosts `session_id`'s room.
    ///
    /// Asked before admitting an owning daemon to it: a peer told to join a room nobody opened
    /// waits out its deadline against a participant that never arrives.
    pub fn hosts(&self, session_id: &str) -> bool {
        self.lock_rooms().contains_key(session_id)
    }

    // There is deliberately no `broadcast_activity` here, and adding one back would reintroduce a
    // bug this feature already shipped once.
    //
    // The poll loop is the **sole** broadcaster: it attributes each new record to the tick whose
    // delta covers it, stamps `activity_seq`, and publishes through its own clone of this
    // publisher. A second door — an RPC handler pushing a record the moment it arrives — publishes
    // *before* the tick holding that record's delta exists, so a client reacting to it looks the
    // delta up and is told `UnknownCall`; and once both doors are open, every claude-cli record
    // goes out twice, the early copy carrying `activity_seq: 0`.
    //
    // `activity_publisher` stays because the registry has to hand the poll loop its clone, and
    // because answering `None` for an unhosted session is the branch an RPC route tests.

    /// Whether this daemon currently hosts the room for `codebase_session_id`. The room-admission
    /// handshake (PRD § "What attach does" step 3) consults this to refuse admitting an owning daemon
    /// to a session this daemon does not control — an unknown id is `NOT_FOUND`, never a token for a
    /// room nobody hosts.
    pub fn contains(&self, codebase_session_id: &str) -> bool {
        self.lock_rooms().contains_key(codebase_session_id)
    }

    /// Stop hosting the room belonging to `codebase_session_id`, if this daemon hosts one.
    pub fn close(&self, codebase_session_id: &str) {
        // Dropped with the room rather than kept: an entry per session this daemon ever connected
        // to is a map that only grows for the life of the process.
        self.openings
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .remove(codebase_session_id);
        let removed = self.lock_rooms().remove(codebase_session_id);
        let Some(room) = removed else {
            return;
        };
        if let Some(outbox) = self.agents_outbox.get() {
            outbox.deregister(codebase_session_id);
        }
        log::info!(
            "session_room: closed {} with its session",
            session_room_name(codebase_session_id)
        );

        // Before the tasks are dropped and before this returns, because both callers act on that
        // ordering: `DeleteSession` removes the session directory next, and `RemoveWorktree` the
        // checkout — and `git update-ref -d` in a directory that has gone deletes nothing and
        // reports why. Blocking here rather than on the blocking pool for the same reason: a
        // deletion that had merely been *scheduled* would race the removal it must precede.
        //
        // Deliberately not in `SessionRoomTask::drop`, which also runs when a room is replaced
        // under the same session id and when the registry itself goes away at shutdown. Neither
        // means the session is over: a replacement's client may be fetching the ref this instant
        // and the new room only republishes on its next tick, and a daemon restart leaves every
        // workspace session alive — dropping their refs there would unpin the uncommitted state of
        // every one of them until each room is opened again.
        if let Some(worktree_root) = room.worktree_root.as_deref() {
            // Taken for the whole release, so a tick that was already measuring when this ran
            // either published before it and is deleted here, or finds the ref released and
            // publishes nothing. What it costs is that a close waits out a publish already in
            // flight, bounded by that tick's own git budget.
            let mut released = lock_wip_ref(&room.wip_ref_released);
            *released = true;
            if let Err(reason) = delete_wip_ref(worktree_root, codebase_session_id) {
                // Loud, because what is left behind is a whole worktree of blobs pinned in a
                // repository shared by every checkout of the project, for as long as the ref lives.
                log::error!(
                    "session_room: {} still pins its uncommitted state: {reason}",
                    wip_ref_name(codebase_session_id)
                );
            }
        }

        // Dropped here rather than inside the lock: `Drop` aborts the room's two tasks, and holding
        // the registry across that would make every other opener and closer queue behind it.
        drop(room);
    }

    /// Stop hosting the room of the checkout at `worktree_root`, whichever session owns it.
    ///
    /// `RemoveWorktree` deletes a checkout by path and knows nothing about sessions or rooms; a room
    /// left behind polls a directory that is gone, warning at the poll rate forever.
    pub fn close_for_worktree(&self, worktree_root: &Path) {
        let owning: Vec<String> = self
            .lock_rooms()
            .iter()
            .filter(|(_, task)| {
                task.worktree_root
                    .as_deref()
                    .is_some_and(|held| same_worktree(held, worktree_root))
            })
            .map(|(session_id, _)| session_id.clone())
            .collect();
        for session_id in owning {
            log::info!(
                "session_room: closing {} because its checkout {worktree_root:?} is being removed",
                session_room_name(&session_id)
            );
            self.close(&session_id);
        }
    }

    /// The registry map, taking a poisoned lock's contents rather than panicking.
    ///
    /// Every critical section here is a plain map insert/remove/scan, so a poisoned lock means some
    /// other thread panicked mid-map — recoverable state for this map, and not worth turning a
    /// `StartSession` or a `DeleteSession` into a failure over.
    fn lock_rooms(&self) -> MutexGuard<'_, HashMap<String, SessionRoomTask>> {
        self.rooms.lock().unwrap_or_else(|e| e.into_inner())
    }
}

/// Create the room with its opening metadata, returning the client that keeps that metadata current.
async fn create_room(
    credentials: &LiveKitCredentials,
    room_name: &str,
    measured: &MeasuredWorktree,
) -> Result<RoomMetadataClient, Status> {
    const CREATE_ROOM_TIMEOUT: Duration = Duration::from_secs(30);
    let metadata = RoomMetadataClient::with_api_key(
        &credentials.url,
        &credentials.api_key,
        &credentials.api_secret,
    );
    tokio::time::timeout(
        CREATE_ROOM_TIMEOUT,
        metadata.create_with_metadata(
            room_name,
            &room_metadata_json(&measured.snapshot, &measured.attachments, unix_ms()),
        ),
    )
    .await
    .map_err(|_| {
        Status::deadline_exceeded(format!(
            "creating session room {room_name} timed out after {}s",
            CREATE_ROOM_TIMEOUT.as_secs()
        ))
    })?
    .map_err(|e| Status::internal(format!("creating session room {room_name}: {e}")))?;
    Ok(metadata)
}

/// Mint this daemon's own join token for the room and join it, serving `service` there.
///
/// Awaited by the caller — that is what makes the facilitating daemon the first participant rather
/// than the likeliest one (PRD FR2).
async fn join_room<S: RpcService>(
    credentials: &LiveKitCredentials,
    room_name: &str,
    identity: &str,
    service: S,
) -> Result<JoinedParticipant<S>, Status> {
    let token_generator = TokenGenerator::new(
        credentials.api_key.clone(),
        credentials.api_secret.clone(),
        room_name.to_string(),
        identity.to_string(),
        SESSION_ROOM_TOKEN_TTL,
    );
    LiveKitParticipant::join(
        &credentials.url,
        &token_generator,
        service,
        tddy_livekit::tddy_room_options(crate::ice_gathering_policy(credentials.ice_gathering)),
        None,
        None,
        None,
    )
    .await
    .map_err(|e| Status::internal(format!("joining session room {room_name}: {e:#}")))
}
