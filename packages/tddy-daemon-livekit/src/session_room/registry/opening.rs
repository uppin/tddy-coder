use crate::session_activity_feed::ActivityTail;
use crate::session_room::checkout_measurement::attachment_basenames;
use crate::session_room::checkout_measurement::LocalCheckout;
use crate::session_room::checkout_measurement::MeasuredWorktree;
use crate::session_room::checkout_measurement::{Measurement, WorktreeSource};
use crate::session_room::delta_store::{
    SessionDeltaStore, SESSION_DELTA_RING_BYTES, SESSION_DELTA_RING_TICKS,
};
use crate::session_room::git_diff::{room_metadata_json, unavailable_room_metadata_json};
use crate::session_room::poll::{unix_ms, SessionRoomPoll};
use crate::session_room::registry::create_room;
use crate::session_room::registry::join_room;
use crate::session_room::registry::RoomOpenFailure;
use crate::session_room::registry::SessionRoomHosting;
use crate::session_room::registry::SessionRoomRegistry;
use crate::session_room::registry::SessionRoomTask;
use crate::session_room::registry::SessionTerminalBridge;
use crate::session_room::registry::WipRefRelease;
use crate::session_room::remote_checkout::LiveKitCredentials;
use crate::session_room::tick::BroadcastActivityRows;
use std::path::Path;
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use tddy_daemon_extensions::split_rooms::WorktreeSnapshot;
use tddy_daemon_extensions::OpenedRoom;
use tddy_daemon_kernel_api::api::peer_forwarding::daemon_rpc_identity;
use tddy_daemon_kernel_api::api::peer_forwarding::session_room_name;
use tddy_livekit::{JoinedParticipant, RoomMetadataClient, RpcService};
use tddy_rpc::Status;
use tddy_service_interface::session_activity::SESSION_ACTIVITY_TOPIC;
use tddy_service_interface::session_agents::SESSION_AGENTS_TOPIC;
use tddy_service_interface::worktree_activity::WORKTREE_ACTIVITY_TOPIC;

impl SessionRoomRegistry {
    /// Create the worktree's room, publish its opening metadata, and join it serving `service`.
    ///
    /// `Ok(None)` means this daemon has no LiveKit credentials, so **nothing** was created: the
    /// room is an addition to a worktree-serving daemon, not a prerequisite for one, and an
    /// operator who never configured LiveKit keeps the daemon they had (PRD NFR4).
    ///
    /// A configured daemon that *cannot* host the room fails instead. The agent's join token is
    /// minted for this room and no other, so a session that started with an empty room field would
    /// be a session whose agent has no route to its own checkout — reported as an error rather than
    /// returned as a success with the room quietly missing.
    ///
    /// The order is the point. The room exists, carries its metadata, and has this daemon in it
    /// before the call that opens it answers — and a participant learns where the room is from that
    /// same answer, so the facilitating daemon being the first participant is a consequence of
    /// sequencing rather than a race it hopes to win (PRD FR2). Which call that is depends on the
    /// placement: a split start opens the room itself, because the agent it is about to spawn is
    /// handed a token for it; every other session's room is opened by the connect that first
    /// reaches for it ([`Self::ensure_open`]).
    pub async fn open<S: RpcService>(
        &self,
        hosting: &SessionRoomHosting<'_>,
        service: S,
    ) -> Result<Option<OpenedRoom>, Status> {
        self.open_measured_by(hosting, move || Ok(service), self.local_checkout(hosting)?)
            .await
    }

    /// The source that measures a checkout this daemon holds — what [`Self::open`] and
    /// [`Self::ensure_open`] measure a room's worktree with.
    fn local_checkout(
        &self,
        hosting: &SessionRoomHosting<'_>,
    ) -> Result<Arc<dyn WorktreeSource>, Status> {
        let worktree_root = hosting.worktree_root.ok_or_else(|| {
            Status::internal(format!(
                "session {} has no checkout on this host, so it cannot be measured locally; open its room with a remote source instead",
                hosting.codebase_session_id
            ))
        })?;
        Ok(Arc::new(LocalCheckout {
            git: self.git.clone(),
            room_git: self.room_git.clone(),
            fs: self.fs.clone(),
            worktree_root: worktree_root.to_path_buf(),
            session_dir: hosting.session_dir.to_path_buf(),
            git_timeout: hosting.config.session_room_git_timeout(),
        }))
    }

    /// [`Self::open`] for a checkout this daemon does not hold.
    ///
    /// Only the measurement differs: the room, its RPC surface and its identity are the same, so a
    /// participant cannot tell a split placement from a local one — which is the whole reason the
    /// room lives with the agent rather than with the files (PRD FR3).
    ///
    /// `service` builds what the room serves, and is called only once a room will actually open —
    /// after the credentials check, before anything is created. A daemon with no LiveKit
    /// credentials hosts no room, so it is never asked for a service it could not build; a failure
    /// to build one where a room *would* open is this call's failure, reported before the room
    /// exists.
    pub async fn open_measured_by<S: RpcService>(
        &self,
        hosting: &SessionRoomHosting<'_>,
        service: impl FnOnce() -> Result<S, Status>,
        source: Arc<dyn WorktreeSource>,
    ) -> Result<Option<OpenedRoom>, Status> {
        self.open_staged(hosting, service, source)
            .await
            .map_err(RoomOpenFailure::into_status)
    }

    /// [`Self::open_measured_by`], saying which stage failed.
    async fn open_staged<S: RpcService>(
        &self,
        hosting: &SessionRoomHosting<'_>,
        service: impl FnOnce() -> Result<S, Status>,
        source: Arc<dyn WorktreeSource>,
    ) -> Result<Option<OpenedRoom>, RoomOpenFailure> {
        // Full path: the engine's move_item re-pointing cannot rewrite a bare head inside a `use`
        // (`RoomOpenFailure` moves to `session_room::registry` in the #bounds sweep; its own
        // refusal prescribes writing the path in full).
        use crate::session_room::registry::RoomOpenFailure::{Elsewhere, Server};
        let Some(credentials) = LiveKitCredentials::from_config(hosting.config) else {
            log::debug!(
                "session_room: no LiveKit credentials configured; session {} keeps its worktree and hosts no room",
                hosting.codebase_session_id
            );
            return Ok(None);
        };
        let service = service().map_err(Elsewhere)?;
        let room_name = session_room_name(hosting.codebase_session_id);
        let identity = daemon_rpc_identity(hosting.instance_id);

        // Measured before the room exists so its opening metadata already describes the checkout: a
        // participant that joins in the same instant the daemon does still reads a real summary.
        let mut summary_unavailable = false;
        let measured = match source.measure().await {
            Measurement::Taken(measured) => measured,
            Measurement::HeadUnread { attachments } => {
                log::warn!(
                    "session_room: opening {room_name} for worktree {:?} without a summary: git did not read its HEAD; the next tick tries again",
                    hosting.worktree_root,
                );
                summary_unavailable = true;
                MeasuredWorktree {
                    snapshot: WorktreeSnapshot::default(),
                    attachments,
                }
            }
            Measurement::Unavailable => {
                return Err(Elsewhere(Status::internal(format!(
                    "worktree {:?} could not be measured; its room cannot be opened with a summary of it",
                    hosting.worktree_root,
                ))))
            }
            Measurement::Gone => {
                return Err(Elsewhere(Status::internal(format!(
                    "worktree {:?} does not exist, so there is no checkout for {room_name} to be about",
                    hosting.worktree_root,
                ))))
            }
            Measurement::NotARepository { reason } => {
                log::info!(
                    "session_room: opening {room_name} for worktree {:?} with an empty snapshot: {reason}",
                    hosting.worktree_root,
                );
                MeasuredWorktree {
                    snapshot: WorktreeSnapshot::default(),
                    attachments: attachment_basenames(&*self.fs, hosting.session_dir),
                }
            }
        };

        let opening_metadata = if summary_unavailable {
            unavailable_room_metadata_json(&measured.attachments, unix_ms())
        } else {
            room_metadata_json(&measured.snapshot, &measured.attachments, unix_ms())
        };
        let metadata = create_room(&credentials, &room_name, &opening_metadata)
            .await
            .map_err(Server)?;
        let joined = join_room(&credentials, &room_name, &identity, service)
            .await
            .map_err(Server)?;
        self.register(hosting, &room_name, joined, metadata, measured, source);
        self.abandon_if_session_is_gone(hosting, &room_name)
            .map_err(Elsewhere)?;

        log::info!(
            "session_room: hosting {room_name} as {identity} for worktree {:?}",
            hosting.worktree_root
        );
        Ok(Some(OpenedRoom {
            room: room_name,
            url: credentials.url,
            server_identity: identity,
        }))
    }

    /// [`Self::open`] unless this session's room is already open, and where it is either way.
    ///
    /// The lazy counterpart to `open`, and the one every caller outside a split start uses. A room
    /// is opened when something first needs to reach the session *over LiveKit* — a client
    /// connecting to it, an agent from another daemon attaching to it — rather than when the
    /// session is created. Creating a session is local work over a git checkout, and making it wait
    /// on a room made it cost whatever reaching LiveKit cost: nothing when the server answered, and
    /// the caller's whole patience when the server was configured and unreachable.
    ///
    /// Idempotent and single-flight: concurrent callers for one session take turns, and all but the
    /// first find the room already open and take that answer. See [`Self::openings`] for why
    /// re-checking under a lock is not the same as checking twice.
    ///
    /// Failure here is still failure. A caller that asked to reach a session over LiveKit and
    /// cannot get a room gets the error — what has been removed is the *session's* dependence on
    /// one, not the room's dependence on a reachable server.
    ///
    /// `service` is built only when a room is actually opened here — see [`Self::open_measured_by`].
    pub async fn ensure_open<S: RpcService>(
        &self,
        hosting: &SessionRoomHosting<'_>,
        service: impl FnOnce() -> Result<S, Status>,
        terminal: &dyn SessionTerminalBridge,
    ) -> Result<Option<OpenedRoom>, Status> {
        self.ensure_open_staged(hosting, service, terminal)
            .await
            .map_err(RoomOpenFailure::into_status)
    }

    /// [`Self::ensure_open`], saying which stage failed — for a caller that reports on the
    /// LiveKit server and must tell a failure to reach it from a failure that is the session's.
    pub async fn ensure_open_staged<S: RpcService>(
        &self,
        hosting: &SessionRoomHosting<'_>,
        service: impl FnOnce() -> Result<S, Status>,
        terminal: &dyn SessionTerminalBridge,
    ) -> Result<Option<OpenedRoom>, RoomOpenFailure> {
        let opening = self.opening_lock(hosting.codebase_session_id);
        let _opening_this_session = opening.lock().await;
        let room = match self.already_open(hosting) {
            Some(already) => {
                log::debug!(
                    "session_room: {} is already open; reusing it rather than creating a second",
                    already.room
                );
                Some(already)
            }
            None => {
                self.open_staged(
                    hosting,
                    service,
                    self.local_checkout(hosting)
                        .map_err(RoomOpenFailure::Elsewhere)?,
                )
                .await?
            }
        };
        // The room says where the session is; the bridge is what makes its terminal usable once
        // something is there. Both under this one lock, so a session cannot end up with a room a
        // remote client can find and a terminal it cannot type at.
        //
        // Asked on every pass rather than only on the pass that created the room, because "already
        // open" is a fact about the room alone: a connect whose bridge failed after its room
        // succeeded leaves the next connect to finish the job. That is the same ensure this
        // function is — the work happens when it is wanted — and not a retry: nothing here loops,
        // waits or comes back on its own.
        if room.is_some() {
            terminal
                .bridge(hosting.codebase_session_id)
                .await
                .map_err(RoomOpenFailure::Elsewhere)?;
        }
        Ok(room)
    }

    /// The lock that serialises openings of one session's room. Created on first use and dropped
    /// with the room in [`Self::close`], so the map holds one entry per session that has ever been
    /// connected to rather than one per session this daemon has ever seen.
    fn opening_lock(&self, session_id: &str) -> Arc<tokio::sync::Mutex<()>> {
        Arc::clone(
            self.openings
                .lock()
                .unwrap_or_else(|e| e.into_inner())
                .entry(session_id.to_string())
                .or_default(),
        )
    }

    /// Where this session's room is, when this daemon is already hosting it.
    ///
    /// Derived rather than remembered: the name comes from the session id, the identity from this
    /// daemon's instance id and the URL from its configuration, so a room reported here is
    /// described exactly as the call that opened it described it. Storing the answer would be a
    /// second copy of three values that cannot disagree.
    fn already_open(&self, hosting: &SessionRoomHosting<'_>) -> Option<OpenedRoom> {
        if !self.hosts(hosting.codebase_session_id) {
            return None;
        }
        let credentials = LiveKitCredentials::from_config(hosting.config)?;
        Some(OpenedRoom {
            room: session_room_name(hosting.codebase_session_id),
            url: credentials.url,
            server_identity: daemon_rpc_identity(hosting.instance_id),
        })
    }

    /// Hold the joined connection and start measuring the checkout, under the session's id.
    ///
    /// Registering is what keeps the room alive past this call *and* what makes it closable: the
    /// tasks are spawned here, in the same step that stores the handle, so there is no window in
    /// which a live connection and a git-polling loop exist that nothing can reach.
    fn register<S: RpcService>(
        &self,
        hosting: &SessionRoomHosting<'_>,
        room_name: &str,
        joined: JoinedParticipant<S>,
        metadata: RoomMetadataClient,
        measured: MeasuredWorktree,
        source: Arc<dyn WorktreeSource>,
    ) {
        let stopped = Arc::new(AtomicBool::new(false));
        // Both taken before `serve` consumes the connection: the poll loop broadcasts on the same
        // connection that serves RPC, because a second connection would mean a second participant
        // in a room whose whole claim is that only this daemon is in it. Two topics on that one
        // connection — the checkout's movements and the agent's own calls — because a receiver that
        // wants only commits should not have to decode every tool call to discover that.
        let publisher = joined.broadcast_on(WORKTREE_ACTIVITY_TOPIC);
        let activity = Arc::new(joined.broadcast_on(SESSION_ACTIVITY_TOPIC));
        // A third topic, for the same reason there are two: a consumer that wants the roster should
        // not have to decode every tool call and every commit to find it, and the three carry
        // different schemas.
        let agents = Arc::new(joined.broadcast_on(SESSION_AGENTS_TOPIC));

        let deltas = Arc::new(Mutex::new(SessionDeltaStore::new(
            SESSION_DELTA_RING_TICKS,
            SESSION_DELTA_RING_BYTES,
        )));
        let wip_ref_released: WipRefRelease = Arc::new(Mutex::new(false));

        let serve_stopped = Arc::clone(&stopped);
        let serve_room = room_name.to_string();
        let runtime = tokio::runtime::Handle::current();
        let outbox = Arc::clone(
            self.agents_outbox
                .get_or_init(|| Arc::new(crate::room_outbox::RoomOutbox::new(runtime))),
        );
        let outbox_session = hosting.codebase_session_id.to_string();
        let serve = tokio::spawn(async move {
            joined.serve(Arc::clone(&serve_stopped)).await;
            // Reached only when the connection ended on its own — `close` aborts this task instead.
            // Loud, because from here on the room has no RPC server: every `ExecuteTool` an agent
            // in it makes will wait for a participant that is no longer there, and nothing else in
            // the system notices.
            // TODO: rejoin instead, the way the common room's RPC participant does
            // (`common_room_supervisor::serve_rpc_participant_until_shutdown`) — keeping the
            // broadcast publishers above pointed at the new connection.
            if !serve_stopped.swap(true, Ordering::Relaxed) {
                outbox.deregister(&outbox_session);
                log::error!(
                    "session_room: {serve_room} lost its host; file access and activity in that room have stopped until the session is restarted"
                );
            }
        });

        let poll = tokio::spawn(
            SessionRoomPoll {
                git: self.git.clone(),
                room_git: self.room_git.clone(),
                fs: self.fs.clone(),
                room_name: room_name.to_string(),
                metrics: self.metrics.clone(),
                session_id: hosting.codebase_session_id.to_string(),
                worktree_root: hosting.worktree_root.map(Path::to_path_buf),
                not_a_repository: false,
                seed_unavailable: false,
                git_timeout: hosting.config.session_room_git_timeout(),
                source,
                metadata,
                publisher,
                activity: Arc::clone(&activity),
                deltas: Arc::clone(&deltas),
                broadcast_rows: BroadcastActivityRows::default(),
                activity_tail: Arc::new(Mutex::new(ActivityTail::of_session(hosting.session_dir))),
                wip_ref_released: Arc::clone(&wip_ref_released),
                interval: hosting.config.session_room_poll_interval(),
                previous: measured.snapshot,
                previous_wip_tree: String::new(),
                previous_attachments: measured.attachments,
                next_seq: 0,
                last_delta_seq: None,
                stopped: Arc::clone(&stopped),
            }
            .run(),
        );

        // A session id names one session on one daemon, so a second room under the same id is a
        // room the first one's tasks are still holding open — replaced rather than left running
        // beside it. The previous entry is dropped outside the lock: dropping it aborts two tasks,
        // and no other caller of this registry should wait behind that.
        let previous = self.lock_rooms().insert(
            hosting.codebase_session_id.to_string(),
            SessionRoomTask {
                worktree_root: hosting.worktree_root.map(Path::to_path_buf),
                deltas,
                activity,
                agents,
                wip_ref_released,
                serve,
                poll,
                stopped,
                _open_room: self.open_rooms.as_ref().map(|rooms| rooms.opened()),
            },
        );
        drop(previous);
    }

    /// Undo the open when the session it belongs to was deleted while it was being opened.
    ///
    /// A caller that fails a split start tears the codebase session down immediately, which can
    /// land while this daemon is still inside `StartSession` — its `DeleteSession` then finds
    /// nothing registered, and the room would go on being hosted for a session directory that no
    /// longer exists, for the life of the daemon. Checked *after* registering, so the window is
    /// closed from both ends: a delete arriving later finds the entry, and one that arrived earlier
    /// is caught here.
    fn abandon_if_session_is_gone(
        &self,
        hosting: &SessionRoomHosting<'_>,
        room_name: &str,
    ) -> Result<(), Status> {
        if hosting.session_dir.is_dir() {
            return Ok(());
        }
        self.close(hosting.codebase_session_id);
        Err(Status {
            code: tddy_rpc::Code::Aborted,
            message: format!(
                "session {} was deleted while {room_name} was being opened; the room was closed again",
                hosting.codebase_session_id
            ),
        })
    }
}
