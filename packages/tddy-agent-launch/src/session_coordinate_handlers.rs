//! Family C session RPCs at the `session.SessionService` coordinate.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_git_exec_contract::GitProgram;

use crate::launch_ports::LaunchSessions;
use crate::peer_session_listing::PeerSessionListing;
use tddy_core::output::SESSIONS_SUBDIR;
use tddy_core::read_session_metadata_on;
use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
use tddy_daemon_extensions::ReachedSession;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel::os_user_resolution::resolve_os_user;
use tddy_daemon_kernel::peer_forwarding::PeerRoute;
use tddy_rpc::{Request, RequestTransport, Response, Status};
use tddy_service::proto::exec_tools::ExecuteToolRequest;
use tddy_service::proto::session::ResumeSessionResponse as ConnResumeSessionResponse;
use tddy_service::proto::session::SessionEntry as ConnSessionEntry;
use tddy_service::proto::session::{
    ConnectSessionRequest, ConnectSessionResponse, GetWorktreeSnapshotRequest,
    GetWorktreeSnapshotResponse, ListSessionsRequest, ListSessionsResponse, ResumeSessionResponse,
    SessionEntry, StartSessionEvent, StartSessionRequest, StartSessionResponse,
};
use tddy_session_activity::{session_list_enrichment, session_reader};
use tddy_session_agents::peer_session_answer::resolve_exec_tool_worktree;
use tddy_session_files::attachment_progress::AttachmentProgressSink;
use tddy_session_split::service_util;
use tddy_spawn::spawner;

use tddy_worktree_service::pull_request_view::{apply_cached_pull_request, SessionPullRequests};
use tddy_worktree_service::stream::MpscResultStream;

/// The coordinate a forwarded call from the legacy connection service is addressed at on the peer.
pub(crate) const SESSION_SERVICE: &str = "session.SessionService";

pub use crate::facilitation::{facilitated_checkout, FacilitatedCheckout};

pub fn bridge_conn_resume_response(
    resp: Result<Response<ConnResumeSessionResponse>, Status>,
) -> Result<Response<ResumeSessionResponse>, Status> {
    let resp = resp?;
    Ok(Response::new(crate::family_proto_bridge::wire_same(
        &resp.into_inner(),
    )?))
}

impl LaunchSessions {
    /// The caller's sessions on this host; with `include_peers`, also every other connected
    /// daemon's ([`PeerSessionListing`]).
    pub async fn list_sessions_at_session_coordinate(
        &self,
        request: Request<ListSessionsRequest>,
    ) -> Result<Response<ListSessionsResponse>, Status> {
        let req = request.into_inner();
        let os_user = self.os_user_for_token(&req.session_token)?;
        let local_daemon_id = local_instance_id_for_config(&self.config);
        // Asked once the caller is authenticated, answering while this host's own read runs.
        let peers = req.include_peers.then(|| {
            PeerSessionListing::ask(
                &self.peer_routing,
                &local_daemon_id,
                &req.session_token,
                req.include_starts,
            )
        });
        let entries = self.list_own_sessions_for_user(&os_user).await?;
        let mut listed = PeerSessionListing::listed_with(entries, peers).await;
        if req.include_starts {
            let starts = crate::session_list_starts::RegistryStartLister {
                registry: std::sync::Arc::new(self.task_registry.clone()),
                os_user: os_user.clone(),
                daemon_instance_id: local_daemon_id.clone(),
            };
            use crate::session_list_starts::StartLister as _;
            let own_starts = starts.list_starts().await?;
            let mut all_starts = std::mem::take(&mut listed.starts);
            all_starts.extend(own_starts);
            listed.starts = crate::session_list_starts::starts_still_becoming_sessions(
                all_starts,
                &listed.sessions,
            );
        }
        Ok(Response::new(listed))
    }

    pub async fn start_session_at_session_coordinate(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<StartSessionResponse>, Status> {
        let conn_req: tddy_service::proto::session::StartSessionRequest =
            crate::family_proto_bridge::wire_same(&request.into_inner())?;
        let conn_resp = self
            .start_session_core(conn_req, &AttachmentProgressSink::discarding())
            .await?;
        Ok(Response::new(crate::family_proto_bridge::wire_same(
            &conn_resp.into_inner(),
        )?))
    }

    /// Authenticate `session_token` and find the session `session_id` of its owner: the directory
    /// and the metadata recorded there. The path `ConnectSession` and an extension's own RPC
    /// resolve a session through.
    pub fn resolve_session_for_token(
        &self,
        session_token: &str,
        session_id: &str,
    ) -> Result<(std::path::PathBuf, tddy_core::SessionMetadata), Status> {
        let github_user = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        validate_session_id_segment(session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;
        let session_dir = unified_session_dir_path(&sessions_base, session_id);
        let metadata = read_session_metadata_on(&tddy_fs::DiskFs, &session_dir)
            .map_err(|_| Status::not_found("session not found"))?;
        Ok((session_dir, metadata))
    }

    /// Connecting to a session is a reach: whatever extends sessions beyond this host is told,
    /// with the transport the request came in on, and decides what that costs the caller. LiveKit
    /// opens the session's room in the caller's time for a caller that arrived over LiveKit and
    /// in the background for everyone else, so a local client never waits on a server it does
    /// not use.
    async fn tell_the_reach(
        &self,
        session_id: &str,
        metadata: &tddy_core::SessionMetadata,
        session_dir: PathBuf,
        arrived_over: RequestTransport,
    ) -> Result<(), Status> {
        let worktree_root = match facilitated_checkout(metadata, self.coding_agents.agents()) {
            FacilitatedCheckout::NotFacilitated => return Ok(()),
            FacilitatedCheckout::NoCheckout => {
                log::debug!(
                    "ConnectSession: session {session_id} records no checkout on this daemon, so \
                     its room is not this daemon's to open"
                );
                return Ok(());
            }
            FacilitatedCheckout::Checkout(worktree_root) => worktree_root,
        };
        self.session_reach
            .session_reached(
                ReachedSession {
                    session_id: session_id.to_string(),
                    session_dir,
                    worktree_root,
                    arrived_over,
                },
                Arc::clone(&self.reachable_sessions),
            )
            .await
    }

    pub async fn connect_session_at_session_coordinate(
        &self,
        request: Request<ConnectSessionRequest>,
    ) -> Result<Response<ConnectSessionResponse>, Status> {
        let arrived_over = request.metadata().transport();
        let req = request.into_inner();
        let (session_dir, metadata) =
            self.resolve_session_for_token(&req.session_token, &req.session_id)?;

        let session_type = metadata.session_type.as_deref().unwrap_or_default();

        self.tell_the_reach(&req.session_id, &metadata, session_dir, arrived_over)
            .await?;

        // The *terminal* room, which is a different room with different participants. Only a
        // `tddy_coder` launch has one. A CLI agent's session or a no-agent session has none: its
        // PTY is served over gRPC and bridged into the lobby, never into a room of its own, so
        // these answer with empty coordinates — as they did before the session room above existed.
        let has_terminal_room = matches!(
            crate::harness_from_spec::recorded_session_launch(
                &self.coding_agents,
                Some(session_type),
                metadata.tool.as_deref(),
            ),
            Ok(crate::harness_from_spec::SessionLaunch::TddyCoder)
        );
        if !has_terminal_room {
            return Ok(Response::new(ConnectSessionResponse {
                livekit_room: String::new(),
                livekit_url: String::new(),
                livekit_server_identity: String::new(),
            }));
        }

        let livekit_url = self
            .config
            .livekit
            .as_ref()
            .and_then(|l| l.public_url.clone())
            .or_else(|| self.config.livekit.as_ref().and_then(|l| l.url.clone()))
            .ok_or_else(|| Status::internal("LiveKit URL not configured"))?;
        let livekit_room = metadata
            .livekit_room
            .ok_or_else(|| Status::failed_precondition("session has no LiveKit room"))?;
        let instance = spawner::livekit_spawn_daemon_instance_id(&self.config);
        let livekit_server_identity =
            spawner::livekit_server_identity_for_session(instance.as_deref(), &req.session_id);
        log::debug!(
            "ConnectSession: livekit_server_identity={} session_id={}",
            livekit_server_identity,
            req.session_id
        );
        Ok(Response::new(ConnectSessionResponse {
            livekit_room,
            livekit_url,
            livekit_server_identity,
        }))
    }

    pub async fn get_worktree_snapshot_at_session_coordinate(
        &self,
        request: Request<GetWorktreeSnapshotRequest>,
    ) -> Result<Response<GetWorktreeSnapshotResponse>, Status> {
        let req = request.into_inner();

        // Routed exactly like ExecuteTool, and for the same reason: the caller names the daemon it
        // believes holds the checkout, and a session room on the agent's daemon polls a remote
        // checkout by addressing the codebase daemon. Sharing the classifier and the forward keeps
        // one answer to "which daemon owns this session's files".
        if let Some(answered) = self
            .peer_routing
            .rpc_served_by_peer(
                SESSION_SERVICE,
                "GetWorktreeSnapshot",
                &req.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }

        // The measurement is assembled here, where the files are, and shells out to git — so it
        // runs on the blocking pool under the same budget a local poll uses. A caller that gave up
        // waiting is a caller whose next tick will ask again.
        let (sessions_base, worktree_root) = resolve_exec_tool_worktree(
            &tddy_fs::DiskFs,
            &self.config,
            &self.user_resolver,
            &self.tddy_data_dir,
            &ExecuteToolRequest {
                session_token: req.session_token.clone(),
                session_id: req.session_id.clone(),
                tool_name: "GetWorktreeSnapshot".to_string(),
                args_json: String::new(),
                daemon_instance_id: req.daemon_instance_id.clone(),
                conversation_id: String::new(),
            },
        )?;

        let budget = self.config.session_room_git_timeout();
        let measured_root = worktree_root.clone();
        let git = self.git_program()?;
        let snapshot = tokio::task::spawn_blocking(move || {
            tddy_worktree_service::worktree_measurement::snapshot_worktree_within(
                &git,
                &measured_root,
                budget,
            )
        })
        .await
        .map_err(|e| Status::internal(format!("measuring {worktree_root:?} panicked: {e}")))?;

        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, &req.session_id);
        let attachments = tddy_session_files::session_attachments::list_session_attachments_on(
            &tddy_fs::DiskFs,
            &session_dir,
        )
        .into_iter()
        .map(|a| a.basename)
        .collect();

        Ok(Response::new(GetWorktreeSnapshotResponse {
            head_commit: snapshot.head_commit,
            branch: snapshot.branch,
            changed_paths: snapshot.changed_paths,
            changed_files: snapshot.changed_files,
            lines_added: snapshot.lines_added,
            lines_removed: snapshot.lines_removed,
            untracked_files: snapshot.untracked_files,
            attachments,
        }))
    }

    pub async fn stream_start_session_at_session_coordinate(
        &self,
        request: Request<StartSessionRequest>,
    ) -> Result<Response<MpscResultStream<StartSessionEvent>>, Status> {
        self.rpc_activity.record();
        let req: tddy_service::proto::session::StartSessionRequest =
            crate::family_proto_bridge::wire_same(&request.into_inner())?;
        // Authenticate before classifying the route: forwarding opens an outbound RPC to a peer and
        // holds a pending-call slot on both hosts for the forward's whole deadline, so an
        // unauthenticated caller must never get that far. The resolved user is not used here — the
        // host that runs the session resolves it again under its own mapping — which is the same
        // order the unary `start_session` and `stream_read_host_document` already use.
        let os_user = resolve_os_user(&self.config, &self.user_resolver, &req.session_token)?;

        if let PeerRoute::Forward { peer_instance_id } = self
            .peer_routing
            .classify_daemon_route(&req.daemon_instance_id)?
        {
            log::info!(
                "StreamStartSession: forwarding stream to remote daemon_instance_id={peer_instance_id}"
            );
            let slot = self.peer_routing.common_room_slot("StreamStartSession")?;
            // The session, its worktree and its attachments are created on the peer; only its
            // events cross back, so progress still reaches the client for the slowest case there
            // is — attachment bytes moving between two hosts.
            let rx = tddy_daemon_kernel::peer_calls::forward_stream_start_session(
                slot,
                &peer_instance_id,
                &req,
            )
            .await?;
            let (tx, session_rx) = tokio::sync::mpsc::unbounded_channel();
            tokio::spawn(async move {
                let mut conn_rx = rx;
                while let Some(item) = conn_rx.recv().await {
                    let mapped = match item {
                        Ok(ev) => crate::family_proto_bridge::wire_same(&ev),
                        Err(s) => Err(s),
                    };
                    if tx.send(mapped).is_err() {
                        break;
                    }
                }
            });
            return Ok(Response::new(MpscResultStream::from(session_rx)));
        }

        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<StartSessionEvent, Status>>();
        // The start runs as a task of the daemon's registry: it names itself first (`started`), so
        // the caller can cancel it, and its `CancellationToken` reaches the clone and every step
        // after it. The task is kept and logged, so the start stays readable after it ends.
        let spec = crate::start_task::start_task_spec(&req, &os_user);
        self.task_registry
            .spawn_with(
                crate::start_task::StartTask {
                    service: self.clone(),
                    req,
                    tx,
                    daemon_instance_id: local_instance_id_for_config(&self.config),
                },
                spec,
            )
            .await;
        Ok(Response::new(MpscResultStream::from(rx)))
    }
}

/// Read and enrich this host's sessions for `os_user`: the own-host listing both
/// `ListSessions` and the `WatchSessions` feed's own lister run, on the blocking pool under
/// `timeout`. Tailing a session reads its transcript once, on the listing that first sees it,
/// so the seed is paid for on the blocking thread rather than on the reactor.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn read_and_enrich_own_sessions(
    git: &GitProgram,
    sessions_base: PathBuf,
    local_daemon_id: String,
    session_agent_inference: Arc<
        tddy_session_agents::session_agent_inference::SessionAgentInferenceStore,
    >,
    agent_activity_hub: Arc<tddy_daemon_kernel::AgentActivityHub>,
    coding_agents: Arc<crate::spec_launch::HostCodingAgents>,
    pull_requests: Arc<dyn SessionPullRequests>,
    os_user: String,
    live: tddy_daemon_kernel::live_sessions::LiveSessions,
    timeout: std::time::Duration,
) -> Result<Vec<SessionEntry>, Status> {
    let sessions_base_blocking = sessions_base;
    let git = git.clone();
    service_util::spawn_blocking_with_timeout(timeout, "ListSessions: read and enrich", move || {
        let sessions = session_reader::list_sessions_in_dir_on(
            &tddy_fs::DiskFs,
            &sessions_base_blocking,
            &live,
        )
        .map_err(|e| anyhow::anyhow!(e))?;
        let mut out = Vec::with_capacity(sessions.len());
        let host = ListingHost {
            git: &git,
            sessions_base: &sessions_base_blocking,
            local_daemon_id: &local_daemon_id,
            session_agent_inference: &session_agent_inference,
            agent_activity_hub: &agent_activity_hub,
            coding_agents: Some(&*coding_agents),
            pull_requests: &*pull_requests,
            os_user: &os_user,
        };
        for s in sessions {
            let entry = session_entry_from_listing(&host, s)?;
            out.push(entry);
        }
        Ok(out)
    })
    .await
}

/// The entry a listed session starts as: what its `.session.yaml` says, and nothing else.
///
/// Every other field is left at its default for a later step to fill, so that step is the single
/// source of truth: `apply_session_list_status_to_proto` sets the workflow, recipe, branch, context
/// docs and stack id; the inference in [`session_entry_from_listing`] sets `agent_status` and
/// `last_activity` (UNSPECIFIED is the honest value for a session nothing has been observed on, and
/// stays the value of every session type that runs no agent).
///
/// FIXME(2026-07-12-fast-session-change): `bytes_in`, `bytes_out` and `last_data_received_at` stay
/// zero until a per-session traffic meter is wired for GrpcSessionTerminal sessions the daemon owns;
/// tddy-coder sessions report live counters via the participant runtime instead.
fn session_entry_of_listing(
    local_daemon_id: &str,
    s: session_reader::SessionEntry,
) -> SessionEntry {
    SessionEntry {
        // The name the session was given; empty when it has none.
        display_name: s.display_name,
        session_id: s.session_id,
        created_at: s.created_at,
        status: s.status,
        repo_path: s.repo_path,
        pid: s.pid.unwrap_or(0),
        is_active: s.is_active,
        liveness: liveness_on_the_wire(s.liveness) as i32,
        project_id: s.project_id,
        daemon_instance_id: local_daemon_id.to_owned(),
        tool: s.tool,
        session_type: s.session_type,
        updated_at: s.updated_at,
        livekit_room: s.livekit_room,
        previous_session_id: s.previous_session_id,
        // A split session's pairing. Empty for a co-located session, which is every session that
        // does not name another daemon as its codebase host.
        codebase_daemon_instance_id: s.codebase_daemon_instance_id,
        codebase_session_id: s.codebase_session_id,
        ssh_config_host: s.ssh_config_host,
        target: s
            .target
            .as_ref()
            .map(crate::remote_agent_launch::proto_of_session_target),
        managed_codebase: s.managed_codebase,
        sandbox: s.sandbox,
        session_role: s.session_role,
        reads_host_paths: s.reads_host_paths,
        orchestration_mark: s.orchestration_mark.map(orchestration_mark_proto),
        ..SessionEntry::default()
    }
}

fn orchestration_mark_proto(
    mark: tddy_core::OrchestrationMark,
) -> tddy_service::proto::session::OrchestrationMark {
    tddy_service::proto::session::OrchestrationMark {
        mark: mark.mark.as_str().to_string(),
        note: mark.note.unwrap_or_default(),
        set_by_session_id: mark.set_by_session_id,
        at_unix_ms: mark.at_unix_ms,
    }
}

/// What each listed session is enriched against: this daemon, and the user whose sessions they are.
struct ListingHost<'a> {
    git: &'a GitProgram,
    sessions_base: &'a Path,
    local_daemon_id: &'a str,
    session_agent_inference:
        &'a Arc<tddy_session_agents::session_agent_inference::SessionAgentInferenceStore>,
    agent_activity_hub: &'a Arc<tddy_daemon_kernel::AgentActivityHub>,
    coding_agents: Option<&'a crate::spec_launch::HostCodingAgents>,
    pull_requests: &'a dyn SessionPullRequests,
    os_user: &'a str,
}

fn session_entry_from_listing(
    host: &ListingHost<'_>,
    s: session_reader::SessionEntry,
) -> Result<ConnSessionEntry, anyhow::Error> {
    let &ListingHost {
        git,
        sessions_base: sessions_base_blocking,
        local_daemon_id,
        session_agent_inference,
        agent_activity_hub,
        coding_agents,
        pull_requests,
        os_user,
    } = host;
    let session_dir = sessions_base_blocking
        .join(SESSIONS_SUBDIR)
        .join(&s.session_id);
    let mut entry = session_entry_of_listing(local_daemon_id, s);
    let mut conn_entry: ConnSessionEntry = crate::family_proto_bridge::wire_same(&entry)
        .map_err(|s| anyhow::anyhow!(s.to_string()))?;
    if let Err(e) = session_list_enrichment::apply_session_list_status_to_proto(
        git,
        &(std::sync::Arc::new(tddy_fs::DiskFs) as std::sync::Arc<dyn tddy_fs::Fs>),
        coding_agents.map(|agents| agents.agents()),
        &session_dir,
        &mut conn_entry,
    ) {
        log::warn!(
            target: "tddy_daemon::connection_service",
            "ListSessions: enrichment failed for {}: {}",
            session_dir.display(),
            e
        );
    }
    // The branch is known only once enrichment has read the changeset.
    apply_cached_pull_request(pull_requests, os_user, &mut conn_entry);
    entry = crate::family_proto_bridge::wire_same(&conn_entry)
        .map_err(|s| anyhow::anyhow!(s.to_string()))?;
    // Only a session that runs an agent is tailed — the same gate
    // `report_session_status` applies (the agent declares `hooks`), and for the same reason: those
    // are the sessions that write a conversation. A `workspace` session holds a clone
    // and would spend a subscription and a file read to conclude UNSPECIFIED.
    let tails_conversation = coding_agents
        .and_then(|agents| agents.agents().for_session_type(&entry.session_type))
        .is_some_and(|spec| spec.has(tddy_coding_agent_specs::Capability::Hooks));
    if tails_conversation {
        session_agent_inference.ensure_tailing(agent_activity_hub, &entry.session_id, &session_dir);
        let inferred = tddy_session_agents::session_agent_inference::inferred_activity(
            tddy_core::SessionActivityStatus::from_wire(&entry.activity_status),
            session_agent_inference.latest(&entry.session_id).as_ref(),
        );
        entry.agent_status =
            tddy_session_agents::session_agent_inference::session_agent_status(inferred.as_ref())
                as i32;
        entry.last_activity = inferred
            .as_ref()
            .and_then(tddy_session_agents::session_agent_status::AgentActivity::to_proto);
    }
    Ok(entry)
}

pub use crate::{svc_resume_session, svc_signal_delete_session};

/// `liveness` as `SessionEntry` carries it (`#live-truth` 3/5).
fn liveness_on_the_wire(
    liveness: tddy_session_activity::session_reader::SessionLiveness,
) -> tddy_service::proto::session::SessionLiveness {
    use tddy_service::proto::session::SessionLiveness as Wire;
    use tddy_session_activity::session_reader::SessionLiveness;
    match liveness {
        SessionLiveness::Live => Wire::Live,
        SessionLiveness::Unreachable => Wire::Unreachable,
        SessionLiveness::WasLive => Wire::WasLive,
        SessionLiveness::Stopped => Wire::Stopped,
    }
}
