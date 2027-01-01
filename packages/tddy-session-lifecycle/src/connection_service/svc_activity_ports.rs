//! What this daemon hands `tddy-session-activity` so that crate can serve
//! `activity.ActivityService`, and the routing it keeps for itself.
//!
//! The eight activity, status, notification and replay methods are `tddy-session-activity`'s; what
//! stays here is the six answers only a daemon has — which OS user a session token belongs to,
//! where this host keeps its data, which hub its sandboxes publish into, whether it raises
//! notifications at all, how it names a session to an operator, and which session rooms it
//! measured.
//!
//! Five of the eight also **route**: a request naming another daemon is served by that daemon, not
//! here. That decision needs the eligible-daemon roster, the common room slot and the LiveKit
//! forwarding clients, none of which `tddy-session-activity` may reach for — its module header says
//! so — which is why [`PeerRoutedActivity`] wraps the crate's implementation rather than the crate
//! growing a transport. Two of the five are not forwarded at all but *refused*, and that refusal
//! stays here too: it is a statement about this transport's idle deadline, not about activity.

pub(super) mod hook_delivery;
mod hook_relay;
mod orchestrator_message;
mod orchestrator_presence;

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel::user_paths::sessions_base_for_user;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::activity::{
    AcpReplayFrame, ActivityService, AgentActivityDeltaChunk, AgentActivityDeltaRequest,
    AgentActivityRecord, AwaitQuestionAnswerRequest, AwaitQuestionAnswerResponse,
    GetAcpReplayPageRequest, GetAcpReplayPageResponse, GetAcpToolCallDetailRequest,
    GetAcpToolCallDetailResponse, IsSessionTerminalServedRequest, IsSessionTerminalServedResponse,
    ReportAgentActivityRequest, ReportAgentActivityResponse, ReportOperatorNotificationRequest,
    ReportOperatorNotificationResponse, ReportSessionStatusRequest, ReportSessionStatusResponse,
    SessionNotificationEvent, SessionUsageSnapshot, StreamAcpReplayRequest,
    StreamSessionActivityRequest, StreamSessionNotificationsRequest, StreamSessionUsageRequest,
};
use tddy_session_activity::service::WantsSessionActivity;
use tddy_session_activity::{ActivityPorts, ActivityServiceImpl, AnswerWaitPorts, SessionLabels};
use tddy_worktree_service_api::api::stream::MpscResultStream;

use super::DaemonSessionHost;
use crate::connection_service::svc_activity_ports::orchestrator_presence::ServedTerminalPresence;
use tddy_daemon_kernel::peer_forwarding::PeerRoute;

/// The coordinate a forward is addressed at on the peer. A forwarded call has to land on the same
/// method of the same service there, which is where the peer declares these eight.
///
/// Read from `tddy-service-interface` so the entry this daemon mounts, the peer it forwards to and every
/// out-of-process subscriber are named from one place.
const ACTIVITY_SERVICE: &str = tddy_service_interface::session_activity::ACTIVITY_SERVICE;

/// The peer query whether a daemon serves an orchestrator's main terminal
/// (`ActivityService.IsSessionTerminalServed`), as the peer's routing names it.
const PRESENCE_RPC: &str = "IsSessionTerminalServed";

impl DaemonSessionHost {
    /// The `activity.ActivityService` entry this daemon registers.
    ///
    /// Public because it is wiring: the host that assembles the roster registers it
    /// (`runtime::build`), and an acceptance test that asks what this coordinate does with a
    /// request has to address the entry the host mounts rather than a re-assembled lookalike.
    #[must_use]
    pub fn activity_entry(&self) -> tddy_rpc::ServiceEntry {
        tddy_rpc::ServiceEntry {
            name: ACTIVITY_SERVICE,
            service: Arc::new(
                tddy_service_interface::proto::activity::ActivityServiceServer::new(
                    self.activity_service(),
                ),
            ) as Arc<dyn tddy_rpc::RpcService>,
        }
    }

    /// This daemon's activity surface: the crate's eight handlers, with the routed ones answered by
    /// the daemon that holds the transcript.
    ///
    /// Public because it *is* the surface, served over more than one transport from this one
    /// instance: [`Self::activity_entry`] is it over `tddy-rpc`, and `runtime::build` wraps the
    /// same value in the generated tonic adapter for the local Unix socket.
    ///
    /// **There is no compatibility shim.** All eight methods were deleted from
    /// `the pre-unbundle monolithic RPC coordinate` — from `connection.proto` (down to 33 rpcs) and from
    /// `connection_tonic_adapter.rs` alike — so a caller still addressing the old coordinate is
    /// answered `unimplemented` rather than delegated here. Every consumer moved in the same PR;
    /// the constants this module and its callers read exist so the next one cannot be missed
    /// silently.
    #[must_use]
    pub fn activity_service(&self) -> PeerRoutedActivity {
        let mut local = ActivityServiceImpl::new(self.activity_ports())
            .with_question_answers(self.answer_wait_ports())
            .with_path_access(self.path_access_requests())
            .with_agents(self.coding_agents.agents_shared())
            .with_own_session_ssh_keys(self.launch_sessions().own_session_ssh_keys())
            .with_session_names(Arc::new(
                tddy_core::session_display_name::RecordedSessionNames {
                    fs: Arc::clone(&self.fs),
                },
            ));
        if let Some(accounting) = self.installs.usage.clone() {
            local = local.with_usage_accounting(accounting);
        }
        PeerRoutedActivity {
            connection: self.clone(),
            local,
        }
    }

    /// What `AwaitQuestionAnswer` holds a hook with: this daemon's registry, its served terminals
    /// as the orchestrator's presence. How long a hook is held is each session's own recorded wait
    /// (`#agent-tools 19/19`).
    fn answer_wait_ports(&self) -> AnswerWaitPorts {
        AnswerWaitPorts {
            pending: self.pending_answers(),
            presence: Arc::new(ServedTerminalPresence {
                terminals: self.terminal_sessions(),
                connection: self.clone(),
            }),
        }
    }

    /// The six host answers the eight handlers need, each read off this daemon.
    fn activity_ports(&self) -> ActivityPorts {
        let for_tokens = self.clone();
        ActivityPorts {
            fs: Arc::clone(&self.fs),
            // `resolve_os_user` already draws the crate's two distinct refusals — an unverifiable
            // token is `UNAUTHENTICATED`, a GitHub user with no `users[]` row is
            // `PERMISSION_DENIED` — from this daemon's own config, and in that order.
            os_users: Arc::new(move |session_token: &str| {
                for_tokens.resolve_os_user(session_token)
            }),
            tddy_data_dir: self.tddy_data_dir.clone(),
            // The same `Arc` the sandbox tool handler and the hook path publish into, so an in-jail
            // tool call and a `claude` hook reach one stream.
            activity: self.registries.agent_activity_hub.clone(),
            conversation_frames: self.registries.agent_conversation_frames.clone(),
            user_dirs: Arc::new(tddy_daemon_kernel::user_paths::OsUserDirs),
            session_labels: Arc::new(SessionsNamedAsListSessionsNamesThem {
                fs: Arc::clone(&self.fs),
                agents: self.coding_agents.agents_shared(),
            }),
            deltas: Arc::clone(&self.ports.session_delta_stores),
            notifications: self.installs.session_notification_bus.clone(),
            // The routing id, as `svc_session_files_ports` hands it: the one a web client names in
            // `?host=` to reach a session on this daemon.
            daemon_instance_id: tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(
                &self.config,
            ),
            usage_bindings: Arc::new(self.coding_agents.usage_bindings()),
            // The sessions a watch here, or a peer's follow, asks the `activity` events of. The
            // relay is late-bound — it starts after the service is built — so the port holds the
            // handle, not the relay.
            wants_activity: Some(Arc::new(SessionsAWatchOrFollowAsksFor {
                fs: Arc::clone(&self.fs),
                watches: self.session_watches(),
                relay: self.notification_relay_handle(),
                tddy_data_dir: self.tddy_data_dir.clone(),
            })),
        }
    }
}

/// The sessions this host's watches, or a peer watch's follow interest, ask the `activity` events
/// of. The changeset `docs/dev/1-WIP/2026-11-30-watch-any-activity.md` records them: an activity
/// record is published — and so recorded — only while something asks.
struct SessionsAWatchOrFollowAsksFor {
    watches: Option<Arc<dyn tddy_session_activity::api::session_inbox::SessionFollowing>>,
    relay: Arc<
        std::sync::OnceLock<
            Arc<dyn tddy_session_activity::api::notification_relay::NotificationRelaying>,
        >,
    >,
    tddy_data_dir: PathBuf,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

#[async_trait]
impl WantsSessionActivity for SessionsAWatchOrFollowAsksFor {
    async fn wants_activity(&self, os_user: &str, project_id: &str, session_id: &str) -> bool {
        // A peer's follow that asked for activity: the session's ends are published for it
        // whatever the local watches do.
        let interested = self
            .relay
            .get()
            .is_some_and(|relay| relay.has_activity_interest(project_id, session_id));
        let Some(watches) = self.watches.as_ref() else {
            return interested;
        };
        // A local watch's ask is resolved through the session's changeset — its `started_by_me`
        // watches select by the orchestrator there — which is read only once something asks.
        if !interested && !watches.has_activity_watch(project_id).await {
            return false;
        }
        let orchestrator = sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .and_then(|sessions_base| {
                tddy_core::read_changeset_on(
                    &*self.fs,
                    &unified_session_dir_path(&sessions_base, session_id),
                )
                .ok()
            })
            .and_then(|changeset| changeset.orchestrator_session_id);
        watches
            .wants_activity(project_id, session_id, orchestrator.as_deref())
            .await
            || interested
    }
}

/// A session's display label, read from the same values `ListSessions` reports to the drawer.
///
/// Answered by `crate::session_notifications::resolve_session_label` rather than re-derived,
/// because the fallback reads `session_list_enrichment` — the module serving `ListSessions`, family
/// C, which this node keeps in the daemon. A second rule would name sessions correctly right up
/// until the two disagreed.
struct SessionsNamedAsListSessionsNamesThem {
    /// This daemon's coding agents: which recorded session types run no workflow.
    agents: Arc<tddy_coding_agent_specs::CodingAgentRegistry>,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl SessionLabels for SessionsNamedAsListSessionsNamesThem {
    fn label_for(&self, sessions_base: &std::path::Path, session_id: &str) -> String {
        crate::session_notifications::resolve_session_label(
            &self.fs,
            Some(&*self.agents),
            sessions_base,
            session_id,
        )
    }
}

/// The crate's eight handlers, with the routed ones answered by the daemon that holds the
/// transcript.
///
/// The wrapper is *this* side of the boundary for the reason node 6's `PeerRoutedSessionFiles`
/// gives: it implements the generated service trait rather than wrapping the entry's encoded
/// [`tddy_rpc::RpcService`], so the fork sits in front of the *handler* — the layer it was in
/// before this node moved these methods off `the pre-unbundle monolithic RPC coordinate`. Routing a step later,
/// at the transport, would leave every in-process caller of the surface serving a request that
/// names another host out of this host's own directories, and would decode each routed request a
/// second time to find the id it routes on.
pub struct PeerRoutedActivity {
    connection: DaemonSessionHost,
    /// The `tddy-session-activity` implementation, which serves every request this daemon keeps.
    local: ActivityServiceImpl,
}

impl PeerRoutedActivity {
    /// Record one line of a session's agent transcript: always this daemon's own, as the follower
    /// that read it runs here.
    pub async fn record_transcript_line(
        &self,
        line: tddy_session_activity_api::api::transcript_line::TranscriptLine,
    ) -> Result<(), tddy_rpc::Status> {
        self.local.record_transcript_line(line).await
    }

    /// The peer one of the two forwarded unary calls is addressed at — or `None` when the call is
    /// this daemon's own to serve.
    ///
    /// Routed **before** the caller is authenticated, as these were on
    /// `the pre-unbundle monolithic RPC coordinate`: the caller is usually a relay with no local sessions, whose
    /// token the daemon holding the transcript is the one to verify.
    fn forward_target(
        &self,
        rpc_name: &str,
        daemon_instance_id: &str,
    ) -> Result<Option<String>, Status> {
        let PeerRoute::Forward { peer_instance_id } = self
            .connection
            .classify_addressed_daemon_route(rpc_name, daemon_instance_id)?
        else {
            return Ok(None);
        };
        log::info!("{rpc_name}: forwarding RPC to remote daemon_instance_id={peer_instance_id}");
        Ok(Some(peer_instance_id))
    }

    /// Refuse — rather than forward — one of the two long-lived streams addressed at a peer.
    ///
    /// TODO(agent-activity): forward these to a peer daemon over
    /// `forward_server_stream_to_peer`. The primitive exists and carries an idle deadline sized
    /// for a short-lived stream; these two are long-lived and open-ended, so migrating them needs a
    /// keepalive frame (or a per-call deadline) first — otherwise an idle session's activity stream
    /// would be terminated as a stalled peer. Refused rather than served locally, because a
    /// request addressed to another daemon answered from this host's log is an answer about the
    /// wrong session, indistinguishable from the truth.
    fn refuse_if_addressed_at_a_peer(
        &self,
        rpc_name: &str,
        daemon_instance_id: &str,
    ) -> Result<(), Status> {
        match self
            .connection
            .classify_addressed_daemon_route(rpc_name, daemon_instance_id)?
        {
            PeerRoute::Forward { peer_instance_id } => Err(Status::unimplemented(format!(
                "{rpc_name} forwarding to remote daemon_instance_id={peer_instance_id} is not supported yet"
            ))),
            PeerRoute::Local => Ok(()),
        }
    }

    /// Forward one unary activity call and decode the peer's answer.
    async fn forwarded<Req, Resp>(
        &self,
        rpc_name: &str,
        peer: &str,
        request: &Req,
    ) -> Result<Resp, Status>
    where
        Req: prost::Message,
        Resp: prost::Message + Default,
    {
        let slot = self.connection.common_room_slot(rpc_name)?;
        let answered = slot
            .forward_to_peer(peer, ACTIVITY_SERVICE, rpc_name, request.encode_to_vec())
            .await?;
        Resp::decode(answered.as_slice())
            .map_err(|e| Status::internal(format!("decode {rpc_name} answer from peer: {e}")))
    }

    /// The same bump every `the pre-unbundle monolithic RPC coordinate` handler makes: in relay mode the idle
    /// monitor shuts the process down, and a client that has moved to this coordinate is still a
    /// client using it.
    fn record_activity(&self) {
        self.connection.record_rpc_activity();
    }
}

#[async_trait]
impl ActivityService for PeerRoutedActivity {
    /// Not routed: a hook runs on the host holding the session it reports on, so a `daemon_instance_id`
    /// has no meaning here and the request carries none.
    async fn report_session_status(
        &self,
        request: Request<ReportSessionStatusRequest>,
    ) -> Result<Response<ReportSessionStatusResponse>, Status> {
        self.local.report_session_status(request).await
    }

    async fn report_agent_activity(
        &self,
        request: Request<ReportAgentActivityRequest>,
    ) -> Result<Response<ReportAgentActivityResponse>, Status> {
        self.local.report_agent_activity(request).await
    }

    /// Not routed, for the reason `report_session_status` is not: the hook waits on the host that
    /// holds its session.
    async fn await_question_answer(
        &self,
        request: Request<AwaitQuestionAnswerRequest>,
    ) -> Result<Response<AwaitQuestionAnswerResponse>, Status> {
        self.local.await_question_answer(request).await
    }

    /// Not routed: the question is *to* the daemon it arrived on — does it serve this terminal —
    /// and carries no `daemon_instance_id`, so a peer's answer is never forwarded again.
    async fn is_session_terminal_served(
        &self,
        request: Request<IsSessionTerminalServedRequest>,
    ) -> Result<Response<IsSessionTerminalServedResponse>, Status> {
        self.local.is_session_terminal_served(request).await
    }

    /// Not routed, for the reason `report_session_status` is not: `tddy-tools notify` runs inside
    /// the session it notifies about, on the host that holds it.
    async fn report_operator_notification(
        &self,
        request: Request<ReportOperatorNotificationRequest>,
    ) -> Result<Response<ReportOperatorNotificationResponse>, Status> {
        self.local.report_operator_notification(request).await
    }

    /// Not routed, for the same reason: `tddy-tools rename-session` runs inside the session it
    /// names, on the host that holds it.
    async fn rename_own_session(
        &self,
        request: Request<tddy_service_interface::proto::activity::RenameOwnSessionRequest>,
    ) -> Result<Response<tddy_service_interface::proto::activity::RenameOwnSessionResponse>, Status>
    {
        self.local.rename_own_session(request).await
    }

    /// Not routed, for the same reason: `tddy-tools git-ssh` runs inside the session it settles a
    /// key for, and asks the host that holds it.
    async fn settle_own_ssh_key(
        &self,
        request: Request<tddy_service_interface::proto::activity::SettleOwnSshKeyRequest>,
    ) -> Result<Response<tddy_service_interface::proto::activity::SettleOwnSshKeyResponse>, Status>
    {
        self.local.settle_own_ssh_key(request).await
    }

    /// Not routed: an orchestrator's access requests are held by the daemon that runs it, which is
    /// the one serving its session pane.
    async fn list_path_access_requests(
        &self,
        request: Request<tddy_service_interface::proto::activity::ListPathAccessRequestsRequest>,
    ) -> Result<
        Response<tddy_service_interface::proto::activity::ListPathAccessRequestsResponse>,
        Status,
    > {
        self.local.list_path_access_requests(request).await
    }

    /// Not routed, for the same reason.
    async fn answer_path_access(
        &self,
        request: Request<tddy_service_interface::proto::activity::AnswerPathAccessRequest>,
    ) -> Result<Response<tddy_service_interface::proto::activity::AnswerPathAccessResponse>, Status>
    {
        self.local.answer_path_access(request).await
    }

    type StreamSessionActivityStream = MpscResultStream<AgentActivityRecord>;

    async fn stream_session_activity(
        &self,
        request: Request<StreamSessionActivityRequest>,
    ) -> Result<Response<Self::StreamSessionActivityStream>, Status> {
        self.record_activity();
        self.refuse_if_addressed_at_a_peer(
            "StreamSessionActivity",
            &request.get_ref().daemon_instance_id,
        )?;
        self.local.stream_session_activity(request).await
    }

    type StreamSessionUsageStream = MpscResultStream<SessionUsageSnapshot>;

    /// Refused when addressed at a peer, exactly as `StreamSessionActivity` is: a session's usage
    /// is read from its own host's files.
    async fn stream_session_usage(
        &self,
        request: Request<StreamSessionUsageRequest>,
    ) -> Result<Response<Self::StreamSessionUsageStream>, Status> {
        self.record_activity();
        self.refuse_if_addressed_at_a_peer(
            "StreamSessionUsage",
            &request.get_ref().daemon_instance_id,
        )?;
        self.local.stream_session_usage(request).await
    }

    type StreamSessionNotificationsStream = MpscResultStream<SessionNotificationEvent>;

    /// Not routed: the stream is daemon-level and the request names no daemon — a client subscribes
    /// to the host it is talking to.
    async fn stream_session_notifications(
        &self,
        request: Request<StreamSessionNotificationsRequest>,
    ) -> Result<Response<Self::StreamSessionNotificationsStream>, Status> {
        self.record_activity();
        self.local.stream_session_notifications(request).await
    }

    type StreamAgentActivityDeltaStream = MpscResultStream<AgentActivityDeltaChunk>;

    /// Not routed, and that is the contract rather than an omission: a delta is a measurement only
    /// the host hosting the session's room took, so a request naming another daemon is answered
    /// `NOT_FOUND` by the crate ("no session room is hosted here") rather than forwarded.
    async fn stream_agent_activity_delta(
        &self,
        request: Request<AgentActivityDeltaRequest>,
    ) -> Result<Response<Self::StreamAgentActivityDeltaStream>, Status> {
        self.record_activity();
        self.local.stream_agent_activity_delta(request).await
    }

    type StreamAcpReplayStream = MpscResultStream<AcpReplayFrame>;

    async fn stream_acp_replay(
        &self,
        request: Request<StreamAcpReplayRequest>,
    ) -> Result<Response<Self::StreamAcpReplayStream>, Status> {
        self.record_activity();
        self.refuse_if_addressed_at_a_peer(
            "StreamAcpReplay",
            &request.get_ref().daemon_instance_id,
        )?;
        self.local.stream_acp_replay(request).await
    }

    async fn get_acp_tool_call_detail(
        &self,
        request: Request<GetAcpToolCallDetailRequest>,
    ) -> Result<Response<GetAcpToolCallDetailResponse>, Status> {
        self.record_activity();
        let req = request.get_ref();
        if let Some(peer) = self.forward_target("GetAcpToolCallDetail", &req.daemon_instance_id)? {
            let answer = self
                .forwarded::<_, tddy_service_interface::proto::activity::GetAcpToolCallDetailResponse>(
                    "GetAcpToolCallDetail",
                    &peer,
                    req,
                )
                .await?;
            return Ok(Response::new(GetAcpToolCallDetailResponse {
                raw_input: answer.raw_input,
                raw_output: answer.raw_output,
            }));
        }
        self.local.get_acp_tool_call_detail(request).await
    }

    async fn get_acp_replay_page(
        &self,
        request: Request<GetAcpReplayPageRequest>,
    ) -> Result<Response<GetAcpReplayPageResponse>, Status> {
        self.record_activity();
        let req = request.get_ref();
        if let Some(peer) = self.forward_target("GetAcpReplayPage", &req.daemon_instance_id)? {
            let answer = self
                .forwarded::<_, tddy_service_interface::proto::activity::GetAcpReplayPageResponse>(
                    "GetAcpReplayPage",
                    &peer,
                    req,
                )
                .await?;
            return Ok(Response::new(GetAcpReplayPageResponse {
                frames: answer.frames,
                first_seq: answer.first_seq,
                at_oldest: answer.at_oldest,
            }));
        }
        self.local.get_acp_replay_page(request).await
    }
}
