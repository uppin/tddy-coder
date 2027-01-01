//! The notification relay on this daemon (n5, cross-host watches and messages): this host's
//! [`NotificationRelay`] sending over the existing peer forward, and the peer-only receiving end.
//!
//! - **Sending.** [`ExecToolRpcHandler::start_notification_relay`] runs the relay of
//!   `tddy_session_activity::notification_relay` over [`DaemonRelayPorts`]: a batch is an
//!   `ExecuteTool` call addressed at the receiving host under the internal name
//!   [`RELAY_SESSION_NOTIFICATIONS`], forwarded through [`PeerRouting::rpc_served_by_peer`] exactly
//!   as a target tool call is. No new transport.
//! - **Receiving.** [`ExecToolRpcHandler::serve_relay_call`] answers the two internal names. They
//!   are never tools: no listing offers them, and a call is served only when it arrived over the
//!   common room, addressed at this host, naming no session, with a body that is a relay request —
//!   and **carrying a relay token**: one a fleet daemon minted with its own signing key under
//!   [`TokenPrincipal::Relay`], for the very GitHub user the body names. An agent holds only user
//!   and agent tokens, so an agent's call is refused however it arrives (on its own host before any
//!   forward, and over a room by the token). A relayed record is accepted only when it is relayed
//!   for a session this host holds in the batch's project, and names that session as its
//!   orchestrator or its message's recipient, or is of a session that session's watch names; it
//!   is then appended to this host's own project log, so its watches, inboxes and wakes see it as
//!   their own.
//!
//! Feature: docs/ft/daemon/project-concept.md#watching-sessions-on-other-hosts

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;
use tddy_host_service::peer_forwarding::PeerForwarding;

use async_trait::async_trait;
use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
use tddy_daemon_auth_session_tokens::SessionTokens;
use tddy_daemon_kernel_api::api::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_github_session_token::{GitHubUser, TokenPrincipal};
use tddy_rpc::{Request, RequestTransport, Status};
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity_api::api::notification_relay::RelayPorts;
use tddy_session_activity_api::api::project_notifications::{record_from_json, RelayedBatch};
use tddy_session_activity_rules::notification_relay::{
    FollowRequest, RelayAck, RelayRequest, FOLLOW_SESSION_NOTIFICATIONS,
    RELAY_SESSION_NOTIFICATIONS,
};
use tddy_session_lifecycle::peer_routing::PeerRouting;
use tddy_tool_engine::EXEC_TOOL_SERVICE;
use tddy_work_queue_rules::sync_wire::is_queue_sync_tool;
use tokio::task::JoinHandle;

use super::watch_wake::WakeCue;
use super::ExecToolRpcHandler;

/// How the relay paces itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct RelayTimings {
    /// How soon a host that did not take a batch is tried again.
    pub retry: Duration,
}

impl Default for RelayTimings {
    /// A host that did not take its batch is tried again after 5 s.
    fn default() -> Self {
        Self {
            retry: Duration::from_secs(5),
        }
    }
}

/// How long a relay token lives: one call, with room for a slow forward.
const RELAY_TOKEN_TTL: Duration = Duration::from_secs(120);

/// The credential a daemon presents on its own relay call to a peer.
#[derive(Clone)]
pub(super) struct RelayCredentials {
    pub(super) routing: PeerRouting,
    /// This daemon's tokens; `None` on a daemon that signs nothing, which cannot relay.
    pub(super) tokens: Option<SessionTokens>,
}

impl RelayCredentials {
    /// A fresh relay token for `github_user`, minted with this daemon's own key.
    fn token_for(&self, github_user: &str) -> Result<String, String> {
        let tokens = self
            .tokens
            .as_ref()
            .ok_or("this daemon signs no tokens, so it cannot relay to its peers")?;
        let user = GitHubUser {
            id: 0,
            login: github_user.to_string(),
            avatar_url: String::new(),
            name: github_user.to_string(),
        };
        Ok(tokens.signer().mint_relay(&user, RELAY_TOKEN_TTL))
    }

    /// `body` as an internal relay call to `host` for `github_user`: its answer, or why none.
    pub(super) async fn call(
        &self,
        host: &str,
        tool_name: &str,
        github_user: &str,
        body: &impl serde::Serialize,
    ) -> Result<ExecuteToolResponse, String> {
        let args_json = serde_json::to_string(body).map_err(|e| format!("serialize: {e}"))?;
        self.call_with_body(host, tool_name, github_user, args_json)
            .await
    }

    /// [`Self::call`] with the body already encoded as the call's `args_json`.
    pub(super) async fn call_with_body(
        &self,
        host: &str,
        tool_name: &str,
        github_user: &str,
        args_json: String,
    ) -> Result<ExecuteToolResponse, String> {
        let request = ExecuteToolRequest {
            session_token: self.token_for(github_user)?,
            session_id: String::new(),
            tool_name: tool_name.to_string(),
            args_json,
            daemon_instance_id: host.to_string(),
            conversation_id: String::new(),
        };
        let answer: ExecuteToolResponse = self
            .routing
            .rpc_served_by_peer(EXEC_TOOL_SERVICE, "ExecuteTool", host, &request)
            .await
            .map_err(|status| status.message().to_string())?
            .ok_or_else(|| format!("host {host} routes to this daemon"))?;
        if answer.is_error {
            return Err(answer.error_message);
        }
        Ok(answer)
    }

    /// Ask `host` to relay one of its sessions' records to this host for a watch here.
    pub(super) async fn follow_on(
        &self,
        host: &str,
        request: &FollowRequest,
    ) -> Result<(), String> {
        self.call(
            host,
            FOLLOW_SESSION_NOTIFICATIONS,
            &request.github_user,
            request,
        )
        .await
        .map(|_| ())
    }
}

/// [`RelayPorts`] over this daemon: its identity, its users, and the peer forward.
struct DaemonRelayPorts {
    config: DaemonConfig,
    tddy_data_dir: PathBuf,
    user_dirs: Arc<dyn UserDirs>,
    credentials: RelayCredentials,
}

#[async_trait]
impl RelayPorts for DaemonRelayPorts {
    fn local_instance_id(&self) -> String {
        local_instance_id_for_config(&self.config)
    }

    fn local_base_instance_id(&self) -> String {
        local_base_instance_id_for_config(&self.config)
    }

    fn github_user_of(&self, os_user: &str) -> Option<String> {
        self.config
            .users
            .mapping_for_os_user(os_user)
            .map(|mapping| mapping.github_user)
    }

    fn sessions_base_for(&self, os_user: &str) -> Option<PathBuf> {
        self.user_dirs
            .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
    }

    async fn relay(&self, host: &str, request: &RelayRequest) -> Result<RelayAck, String> {
        // The recorded host id — a durable id a spawn wrote, on a daemon that mints its routing id
        // per run — resolved to the id the host's current run answers under, so the call is
        // addressed and *named* alike where the peer looks for it. An id the roster answers neither
        // way is sent as recorded: the relay retries, and a peer that rejoins under a row that
        // answers for the recorded id takes the batch then.
        let host = &self
            .credentials
            .routing
            .eligible_daemon_source()
            .routing_instance_id_of(&tddy_host_service::multi_host::DaemonInstanceId(
                host.to_string(),
            ))
            .map(|routed| routed.0)
            .unwrap_or_else(|| host.to_string());
        let answer = self
            .credentials
            .call(
                host,
                RELAY_SESSION_NOTIFICATIONS,
                &request.github_user,
                request,
            )
            .await?;
        serde_json::from_str(&answer.result_json)
            .map_err(|e| format!("host {host} answered no relay acknowledgement: {e}"))
    }

    fn on_roster(&self, host: &str) -> bool {
        self.credentials
            .routing
            .eligible_daemon_source()
            .routing_instance_id_of(&tddy_host_service::multi_host::DaemonInstanceId(
                host.to_string(),
            ))
            .is_some()
    }
}

impl ExecToolRpcHandler {
    /// Start relaying this host's notification-log records to the hosts they concern, keeping the
    /// relay's cursors under `state_dir`. A host with no notification log relays nothing; a relay
    /// whose state cannot be read does not start, and says so in the log.
    pub fn start_notification_relay(
        self: &Arc<Self>,
        state_dir: PathBuf,
        timings: RelayTimings,
    ) -> Option<JoinHandle<()>> {
        let log = self.project_home_host.notification_log.clone()?;
        let ports = Arc::new(DaemonRelayPorts {
            config: self.config.clone(),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: Arc::clone(&self.user_dirs),
            credentials: self.relay_credentials(),
        });
        let relay = match log.open_relay(ports, &state_dir) {
            Ok(relay) => relay,
            Err(e) => {
                log::error!("the notification relay did not start: {e:#}");
                return None;
            }
        };
        if self
            .project_home_host
            .relay
            .set(Arc::clone(&relay))
            .is_err()
        {
            log::error!("the notification relay was started twice; keeping the first");
            return None;
        }
        Some(tokio::spawn(relay.run(timings.retry)))
    }

    /// What this daemon's own relay calls to its peers present.
    pub(super) fn relay_credentials(&self) -> RelayCredentials {
        RelayCredentials {
            routing: self.peer_routing.clone(),
            tokens: self.project_home_host.session_tokens.clone(),
        }
    }

    /// Refuse a relay call whose token is not a relay token a fleet daemon minted for
    /// `github_user`.
    pub(super) fn refuse_a_call_without_a_relay_token(
        &self,
        session_token: &str,
        github_user: &str,
    ) -> Result<(), Status> {
        let refused = || {
            Status::permission_denied(
                "a relay call is served only to a peer daemon: it carries no relay token minted for its user",
            )
        };
        let tokens = self
            .project_home_host
            .session_tokens
            .as_ref()
            .ok_or_else(refused)?;
        let claims = tokens
            .verifier()
            .verify_now(session_token)
            .map_err(|_| refused())?;
        if claims.principal != Some(TokenPrincipal::Relay) || claims.login != github_user {
            return Err(refused());
        }
        Ok(())
    }

    /// Answer a call of one of the relay's internal names — served only as a peer's relay call.
    pub(super) async fn serve_relay_call(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<ExecuteToolResponse, Status> {
        let arrived_from_a_peer = request.metadata().transport() == RequestTransport::LiveKit;
        let req = request.into_inner();
        if !arrived_from_a_peer {
            return Err(Status::permission_denied(format!(
                "{} is not a tool: it is answered only to another daemon over the common room",
                req.tool_name
            )));
        }
        let local = local_instance_id_for_config(&self.config);
        let addressed_here = req.daemon_instance_id.is_empty() || req.daemon_instance_id == local;
        if !addressed_here || !req.session_id.is_empty() {
            return Err(Status::permission_denied(format!(
                "{} is refused: the call is not a relay call addressed at this host",
                req.tool_name
            )));
        }
        if is_queue_sync_tool(&req.tool_name) {
            return self.serve_item_signals(req).await;
        }
        let result_json = if req.tool_name == RELAY_SESSION_NOTIFICATIONS {
            let relay: RelayRequest = serde_json::from_str(&req.args_json)
                .map_err(|e| Status::invalid_argument(format!("not a relay request: {e}")))?;
            self.refuse_a_call_without_a_relay_token(&req.session_token, &relay.github_user)?;
            serde_json::to_string(&self.take_relayed(relay).await?)
        } else {
            let follow: FollowRequest = serde_json::from_str(&req.args_json)
                .map_err(|e| Status::invalid_argument(format!("not a follow request: {e}")))?;
            self.refuse_a_call_without_a_relay_token(&req.session_token, &follow.github_user)?;
            self.take_follow(&follow)?;
            serde_json::to_string(&serde_json::json!({ "following": follow.session_id }))
        }
        .map_err(|e| Status::internal(format!("serialize the answer: {e}")))?;
        Ok(ExecuteToolResponse {
            result_json,
            is_error: false,
            error_message: String::new(),
            job_id: String::new(),
            job_running: false,
        })
    }

    /// The OS user `github_user` maps to here, and where its sessions live.
    pub(super) fn relayed_user(&self, github_user: &str) -> Result<(String, PathBuf), Status> {
        let os_user = self.config.os_user_for_github(github_user).ok_or_else(|| {
            Status::permission_denied(format!(
                "GitHub user {github_user} is not mapped to an OS user on this host"
            ))
        })?;
        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(&os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        Ok((os_user, sessions_base))
    }

    /// Append what a peer relayed to this host's own log, keeping only the records relayed for a
    /// session this host holds in the batch's project, and wake the watching orchestrators.
    async fn take_relayed(&self, relay: RelayRequest) -> Result<RelayAck, Status> {
        let log = self
            .project_home_host
            .notification_log
            .clone()
            .ok_or_else(|| Status::failed_precondition("this host keeps no notification log"))?;
        let (os_user, sessions_base) = self.relayed_user(&relay.github_user)?;
        let mut records = Vec::with_capacity(relay.records.len());
        let mut anchors = std::collections::BTreeSet::new();
        for relayed in relay.records {
            if !holds_session_of_project(
                &self.fs,
                &sessions_base,
                &relayed.anchor_session_id,
                &relay.project_id,
            ) {
                log::warn!(
                    "host {} relayed a record for session {}, which this host does not hold in project {}; dropped",
                    relay.origin_daemon_instance_id,
                    relayed.anchor_session_id,
                    relay.project_id
                );
                continue;
            }
            let record = record_from_json(&relayed.record_json).map_err(|e| {
                Status::invalid_argument(format!("a relayed record is not a log record: {e}"))
            })?;
            if !self
                .concerns(
                    &record,
                    &relayed.anchor_session_id,
                    &relay.project_id,
                    &os_user,
                )
                .await
            {
                log::warn!(
                    "host {} relayed a record of session {} that does not concern session {}; dropped",
                    relay.origin_daemon_instance_id,
                    record.session_id,
                    relayed.anchor_session_id
                );
                continue;
            }
            anchors.insert(relayed.anchor_session_id);
            records.push(record);
        }
        let appended = log
            .append_relayed(RelayedBatch {
                origin: relay.origin_daemon_instance_id,
                project_id: relay.project_id.clone(),
                os_user: os_user.clone(),
                records,
                lost: relay.lost,
                through_seq: relay.through_seq,
            })
            .map_err(|e| Status::internal(format!("append the relayed records: {e:#}")))?;
        if !appended.appended.is_empty() {
            if let Some(cues) = self.project_home_host.relayed_cues.get() {
                for anchor in anchors {
                    // A full channel drops the cue; the next event looks again.
                    let _ = cues.try_send(WakeCue {
                        session_id: anchor,
                        os_user: os_user.clone(),
                        project_id: Some(relay.project_id.clone()),
                    });
                }
            }
        }
        Ok(RelayAck {
            received_through_seq: appended.received_through,
        })
    }

    /// Whether `record` concerns `anchor`, a session of this host: it names `anchor` as the
    /// orchestrator that started its session, or as its message's recipient, or it is of a session
    /// a live watch of `anchor` names.
    async fn concerns(
        &self,
        record: &tddy_session_activity_api::api::project_notifications::ProjectNotificationRecord,
        anchor: &str,
        project_id: &str,
        os_user: &str,
    ) -> bool {
        if record.orchestrator_session_id.as_deref() == Some(anchor)
            || record
                .message
                .as_ref()
                .is_some_and(|message| message.to_session_id == anchor)
        {
            return true;
        }
        let Some(watches) = self.project_home_host.session_watches.as_deref() else {
            return false;
        };
        let owner = tddy_session_activity_api::api::session_watches::WatchOwner {
            project_id: project_id.to_string(),
            session_id: anchor.to_string(),
            os_user: os_user.to_string(),
        };
        watches
            .list(&owner, tddy_daemon_kernel_api::api::now_unix_ms())
            .await
            .iter()
            .any(|listed| listed.watch.filter.session_ids.contains(&record.session_id))
    }

    /// Register a peer's watch as following one of this host's sessions.
    fn take_follow(&self, follow: &FollowRequest) -> Result<(), Status> {
        let relay = self.project_home_host.relay.get().ok_or_else(|| {
            Status::failed_precondition("this host does not relay its sessions' notifications")
        })?;
        let (_, sessions_base) = self.relayed_user(&follow.github_user)?;
        if !holds_session_of_project(
            &self.fs,
            &sessions_base,
            &follow.session_id,
            &follow.project_id,
        ) {
            return Err(Status::not_found(format!(
                "session {} is not a session of project {} on this host",
                follow.session_id, follow.project_id
            )));
        }
        relay.follow(follow);
        Ok(())
    }
}

/// Refuse one of the relay's internal names on `StreamExecuteTool`: a relay call is unary, so a
/// stream naming one is never a relay call.
pub(super) fn refuse_a_relay_name_on_a_stream(tool_name: &str) -> Result<(), Status> {
    if tddy_session_activity_rules::notification_relay::is_relay_tool(tool_name)
        || is_queue_sync_tool(tool_name)
    {
        return Err(Status::permission_denied(format!(
            "{tool_name} is not a tool: it is answered only to another daemon over the common room"
        )));
    }
    Ok(())
}

/// Whether `session_id` has a record under `sessions_base` naming `project_id`.
fn holds_session_of_project(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &std::path::Path,
    session_id: &str,
    project_id: &str,
) -> bool {
    validate_session_id_segment(session_id).is_ok()
        && tddy_core::read_session_metadata_on(
            fs.as_ref(),
            &unified_session_dir_path(sessions_base, session_id),
        )
        .is_ok_and(|metadata| metadata.project_id == project_id)
}
