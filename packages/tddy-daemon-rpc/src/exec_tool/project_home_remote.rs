//! A project-home session's reach across hosts (`#start-parity` 1/9).
//!
//! Three things, all over the existing peer forward ([`PeerRouting::rpc_served_by_peer`]):
//!
//! - **The target's host.** A target tool call whose arguments name another host
//!   ([`target_daemon_instance_id`]) is re-issued whole to that host, with
//!   `ExecuteToolRequest.daemon_instance_id` set, and its answer returned. The tool runs there
//!   unchanged: that host's containment, activity gate and push identity apply.
//! - **The fan-out list.** `ListProjectSessions` asks every other eligible host for its own
//!   sessions by forwarding the same call; a host that does not answer is named, never dropped.
//! - **The caller, confirmed at its owner.** A peer that receives such a call does not hold the
//!   calling session, so it cannot read its role. It asks every other eligible daemon
//!   `ListSessions` with the caller's token, and serves the call only when the daemon that owns the
//!   session reports it with the project-home role; that row's project is the caller's. A call an
//!   ordinary session's agent addresses at a peer itself (`ExecuteTool` forwards before
//!   authenticating) is refused there, because the owner reports its real role.
//!
//! A call served for a caller held elsewhere is served for this host only: its listing does not
//! fan out and its target is not forwarded again, so a call never travels more than one hop.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
use tddy_core::session_metadata::is_orchestrator_role;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_rpc::Status;
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_service::proto::session::{ListSessionsRequest, ListSessionsResponse};
use tddy_session_lifecycle::peer_routing::PeerRouting;
use tddy_session_lifecycle::user_sessions_path::sessions_base_for_user;
use tddy_tool_engine::project_home_git_tools::is_project_home_git_tool;
use tddy_tool_engine::project_home_terminate::TERMINATE_SESSION;
use tddy_tool_engine::project_home_tools::{
    is_project_home_target_tool, is_project_home_tool, is_worktree_target_tool, retarget_args,
    target_daemon_instance_id, ListProjectSessionsResult, UnreachableHost,
};
use tddy_tool_engine::session_file_tools::is_session_file_tool;
use tddy_tool_engine::work_group_session_tools::is_work_group_session_tool;
use tddy_tool_engine::work_item_git_tools::is_stack_git_tool;
use tddy_tool_engine::work_queue_tools::{is_stack_tool, WorkQueueCaller};
use tddy_tool_engine::EXEC_TOOL_SERVICE;
use tddy_worktree_service::session_target::{CodebaseHalf, HomeCaller};

use super::ExecToolRpcHandler;

const SESSION_SERVICE: &str = "session.SessionService";

/// One peer's answer to `ListSessions`: the peer asked, and what it said.
type PeerSessionsAnswer = (String, Result<Option<ListSessionsResponse>, Status>);

impl ExecToolRpcHandler {
    /// Serve a project-home tool call whose calling session this daemon does not hold, once the
    /// daemon that owns it confirms it is a project-home session. `Ok(None)` when the call is not
    /// one: another tool, or a caller held here, which the local path serves.
    ///
    /// For a caller [`authorize_exec_tool_caller`](tddy_session_lifecycle::connection_service::authorize_exec_tool_caller)
    /// has already accepted.
    pub(super) async fn serve_project_home_for_caller_held_elsewhere(
        &self,
        req: &ExecuteToolRequest,
    ) -> Result<Option<ExecuteToolResponse>, Status> {
        if !is_project_home_tool(&req.tool_name)
            && !is_project_home_git_tool(&req.tool_name)
            && !is_stack_tool(&req.tool_name)
            && !is_stack_git_tool(&req.tool_name)
            && !is_work_group_session_tool(&req.tool_name)
            && req.tool_name != tddy_tool_engine::work_group_tools::WORK_GROUP_SPAWN_SESSION
            && !is_session_file_tool(&req.tool_name)
        {
            return Ok(None);
        }
        validate_session_id_segment(&req.session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;
        let os_user = self.os_user_of(&req.session_token)?;
        let sessions_base = sessions_base_for_user(&os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        if unified_session_dir_path(&sessions_base, &req.session_id).is_dir() {
            return Ok(None);
        }
        let (home, owner, listed_role) = self.home_caller_confirmed_at_owner(req).await?;
        if let Some(host) = target_daemon_instance_id(&req.args_json)
            .filter(|host| *host != local_instance_id_for_config(&self.config))
        {
            return Err(Status::failed_precondition(format!(
                "tool {} is refused: a call forwarded from session {}'s host is served only for \
                 this host's sessions, and it names host {host}",
                req.tool_name, req.session_id
            )));
        }
        if tddy_tool_engine::work_group_session_tools::is_work_group_session_tool(&req.tool_name)
            || req.tool_name == tddy_tool_engine::work_group_tools::WORK_GROUP_SPAWN_SESSION
        {
            // The group-session tools (`#pr-groups` 5/5): the member-worktree tool's access rule
            // is the leg's own serve-time check against the queue this host holds; the spawn's
            // owner admission runs there too.
            let caller = WorkQueueCaller {
                session_id: home.session_id,
                project_id: home.project_id,
            };
            return Ok(Some(
                self.serve_group_session_tool_for_caller_held_elsewhere(
                    req,
                    caller,
                    os_user,
                    &sessions_base,
                )
                .await,
            ));
        }
        if is_stack_tool(&req.tool_name) || is_stack_git_tool(&req.tool_name) {
            // The owner's row is confirmed; what the session may do is decided here, per queue,
            // from the queue this host holds — never from its role (`#workqueue` 5/14).
            let caller = WorkQueueCaller {
                session_id: home.session_id,
                project_id: home.project_id,
            };
            if is_stack_tool(&req.tool_name) {
                return Ok(Some(
                    self.serve_stack_tool_for_caller_held_elsewhere(
                        req,
                        caller,
                        os_user,
                        &sessions_base,
                    )
                    .await,
                ));
            }
            return Ok(Some(
                self.serve_stack_git_tool_for_caller_held_elsewhere(
                    req,
                    caller,
                    os_user,
                    &sessions_base,
                )
                .await,
            ));
        }
        if !is_orchestrator_role(&listed_role) {
            return Err(Status::permission_denied(format!(
                "tool {} is served only to a project-home session, and daemon {owner} reports \
                 session {} is not one",
                req.tool_name, req.session_id
            )));
        }
        if is_session_file_tool(&req.tool_name) {
            // The file belongs in the orchestrator's own session, so the call is served by the
            // daemon that holds it: this host never creates a session directory for it.
            let addressed = ExecuteToolRequest {
                daemon_instance_id: owner.clone(),
                ..req.clone()
            };
            return self
                .peer_routing
                .rpc_served_by_peer(EXEC_TOOL_SERVICE, "ExecuteTool", &owner, &addressed)
                .await;
        }
        let port = self.project_home_port(req, os_user, &sessions_base, None, owner)?;
        Ok(Some(port.execute(&home, req).await))
    }

    /// Ask every other eligible daemon, at once, for the sessions `req`'s caller may see: one task
    /// per peer, each answering with the peer it asked.
    fn ask_every_peer_for_sessions(
        &self,
        req: &ExecuteToolRequest,
    ) -> Vec<tokio::task::JoinHandle<PeerSessionsAnswer>> {
        let local_id = local_instance_id_for_config(&self.config);
        let ask = ListSessionsRequest {
            session_token: req.session_token.clone(),
            include_peers: false,
        };
        other_hosts(&self.peer_routing, &local_id)
            .map(|peer| {
                let routing = self.peer_routing.clone();
                let ask = ask.clone();
                tokio::spawn(async move {
                    let answer = routing
                        .rpc_served_by_peer::<_, ListSessionsResponse>(
                            SESSION_SERVICE,
                            "ListSessions",
                            &peer,
                            &ask,
                        )
                        .await;
                    (peer, answer)
                })
            })
            .collect()
    }

    /// The calling session as the daemon that owns it reports it, with that daemon's instance id
    /// and the role its `ListSessions` row lists for it; PERMISSION_DENIED when no daemon reports
    /// the session as its own. Every other eligible daemon is asked, and only a row the owner
    /// reports for itself is believed. Whether that role entitles the caller to the tool it called
    /// is decided by the caller of this, per tool family.
    async fn home_caller_confirmed_at_owner(
        &self,
        req: &ExecuteToolRequest,
    ) -> Result<(HomeCaller, String, String), Status> {
        for asked in self.ask_every_peer_for_sessions(req) {
            let (peer, answer) = asked.await.map_err(|e| {
                Status::internal(format!("asking a daemon for its sessions failed: {e}"))
            })?;
            let listed = match answer {
                Ok(Some(listed)) => listed,
                Ok(None) => continue,
                Err(status) => {
                    log::info!(
                        "project-home caller {}: daemon {peer} could not be asked for its sessions: {}",
                        req.session_id,
                        status.message()
                    );
                    continue;
                }
            };
            let Some(owned) = listed
                .sessions
                .into_iter()
                .find(|s| s.session_id == req.session_id && s.daemon_instance_id == peer)
            else {
                continue;
            };
            // TODO(start-parity): a conversation spawner (a grill-me session) held on another host
            // is refused by the project-home branch, though its own host serves it the start tools
            // and the permission answer. The listing names the session's role but not its recipe,
            // so this host cannot confirm the capability. See
            // docs/dev/todo/2026-10-26-forwarded-conversation-spawner-is-refused-the-start-tools.md
            let listed_role = owned.session_role.clone();
            let home = HomeCaller {
                session_id: owned.session_id,
                project_id: owned.project_id,
            };
            return Ok((home, peer, listed_role));
        }
        Err(Status::permission_denied(format!(
            "tool {} is refused: no daemon confirms session {} as a project-home session",
            req.tool_name, req.session_id
        )))
    }

    /// The target host's answer to a `TerminateSession` tool call naming another host: the same
    /// request, forwarded with the stop-answer deadline — the grace plus slack — instead of the
    /// default forward timeout, which a 30 s grace would otherwise always outlast (`#hard-stop`
    /// 1/5). `Ok(None)` when this host serves the call itself.
    async fn served_terminate_on_target_host(
        &self,
        req: &ExecuteToolRequest,
        host: &str,
    ) -> Result<Option<ExecuteToolResponse>, Status> {
        use prost::Message as _;
        use tddy_daemon_kernel::peer_forwarding::PeerRoute;
        let route = self
            .peer_routing
            .classify_addressed_daemon_route("ExecuteTool", host)?;
        let PeerRoute::Forward { peer_instance_id } = route else {
            return Ok(None);
        };
        let room = self.peer_routing.common_room_slot("ExecuteTool")?;
        let addressed = ExecuteToolRequest {
            daemon_instance_id: host.to_string(),
            ..req.clone()
        };
        let deadline = self.config.session_stop.stop_answer_deadline();
        log::info!("ExecuteTool: forwarding TerminateSession to remote host {peer_instance_id}");
        let answered = room
            .forward_to_peer_within(
                &peer_instance_id,
                EXEC_TOOL_SERVICE,
                "ExecuteTool",
                addressed.encode_to_vec(),
                deadline,
            )
            .await?;
        ExecuteToolResponse::decode(answered.as_slice())
            .map(Some)
            .map_err(|e| Status::internal(format!("decode ExecuteTool response from peer: {e}")))
    }

    /// The target host's answer to `req`, when it is a target tool call naming a host other than
    /// this one: the same request, addressed at that host.
    pub(super) async fn served_on_target_host(
        &self,
        req: &ExecuteToolRequest,
    ) -> Result<Option<ExecuteToolResponse>, Status> {
        if !is_project_home_target_tool(&req.tool_name)
            && !is_stack_tool(&req.tool_name)
            && !is_stack_git_tool(&req.tool_name)
            && !is_work_group_session_tool(&req.tool_name)
        {
            return Ok(None);
        }
        if let Some(host) = target_daemon_instance_id(&req.args_json) {
            if req.tool_name == TERMINATE_SESSION {
                return self.served_terminate_on_target_host(req, &host).await;
            }
            let addressed = ExecuteToolRequest {
                daemon_instance_id: host.clone(),
                ..req.clone()
            };
            return self
                .peer_routing
                .rpc_served_by_peer(EXEC_TOOL_SERVICE, "ExecuteTool", &host, &addressed)
                .await;
        }
        // A worktree tool named with a split session's agent half, naming no host: its checkout
        // is the codebase half, so the call is forwarded there exactly as an explicit host is.
        if !is_worktree_target_tool(&req.tool_name) {
            return Ok(None);
        }
        let Some(target_session_id) = target_session_id_of(&req.args_json) else {
            return Ok(None);
        };
        let Some(codebase) = self.codebase_half_here(req, &target_session_id) else {
            return Ok(None);
        };
        let host = codebase.daemon_instance_id.clone();
        let addressed = ExecuteToolRequest {
            daemon_instance_id: host.clone(),
            args_json: retarget_args(&req.args_json, &codebase),
            ..req.clone()
        };
        self.peer_routing
            .rpc_served_by_peer(EXEC_TOOL_SERVICE, "ExecuteTool", &host, &addressed)
            .await
    }

    /// The codebase half this host's record names for `target_session_id`, when it is a split
    /// session's agent half; `None` for every other session, and for a record that cannot be read
    /// here (the local path then answers with its own refusal).
    fn codebase_half_here(
        &self,
        req: &ExecuteToolRequest,
        target_session_id: &str,
    ) -> Option<CodebaseHalf> {
        if validate_session_id_segment(target_session_id).is_err() {
            return None;
        }
        let os_user = self.os_user_of(&req.session_token).ok()?;
        let sessions_base = sessions_base_for_user(&os_user, Some(&self.tddy_data_dir))?;
        let session_dir = unified_session_dir_path(&sessions_base, target_session_id);
        let metadata = tddy_core::read_session_metadata(&session_dir).ok()?;
        let daemon = metadata.codebase_daemon_instance_id?.trim().to_string();
        let session = metadata.codebase_session_id?.trim().to_string();
        if daemon.is_empty() || session.is_empty() {
            return None;
        }
        Some(CodebaseHalf {
            daemon_instance_id: daemon,
            session_id: session,
        })
    }
}

/// The `session_id` a target tool's arguments name, when they name one.
fn target_session_id_of(args_json: &str) -> Option<String> {
    let args: serde_json::Value = serde_json::from_str(args_json).ok()?;
    let session_id = args.get("session_id")?.as_str()?.trim();
    (!session_id.is_empty()).then(|| session_id.to_string())
}

/// Every eligible host but `local_id`, in roster order.
fn other_hosts(routing: &PeerRouting, local_id: &str) -> impl Iterator<Item = String> {
    let local_id = local_id.to_string();
    routing
        .eligible_instance_ids()
        .into_iter()
        .filter(move |id| *id != local_id)
}

/// Asks every other eligible host for its sessions of the project, by forwarding the home
/// session's own `ListProjectSessions` call to it.
/// Where the cross-host listing's answers are logged, so a session a watch cannot see can be
/// traced to the host that failed to list it.
const LOG_CROSS_HOST_LISTING: &str = "tddy_daemon::project_home_listing";

/// The project-home tools' fan-out list over the other hosts, for one call. Cloned to hand a copy
/// to a cloned project-home port.
#[derive(Clone)]
pub(super) struct PeerSessionLists {
    pub(super) routing: PeerRouting,
    pub(super) local_id: String,
    pub(super) request: ExecuteToolRequest,
}

impl PeerSessionLists {
    /// Every other host's sessions, asked all at once, in roster order — each labelled with the
    /// name this host's roster gives its host, not the one the host answered with.
    pub(super) async fn list(&self) -> ListProjectSessionsResult {
        let asking: Vec<_> = other_hosts(&self.routing, &self.local_id)
            .map(|peer| {
                let routing = self.routing.clone();
                let request = self.request.clone();
                let host = peer.clone();
                (
                    peer,
                    tokio::spawn(async move { ask_for_sessions(&routing, &request, &host).await }),
                )
            })
            .collect();
        let mut result = ListProjectSessionsResult {
            sessions: Vec::new(),
            unreachable_hosts: Vec::new(),
        };
        for (peer, asked) in asking {
            let answer = asked
                .await
                .unwrap_or_else(|e| Err(format!("asking it failed: {e}")));
            match answer {
                Ok(listed) => {
                    log::debug!(
                        target: LOG_CROSS_HOST_LISTING,
                        "peer {peer} listed {} session(s): {:?}",
                        listed.sessions.len(),
                        listed
                            .sessions
                            .iter()
                            .map(|row| (row.session_id.as_str(), row.daemon_instance_id.as_str()))
                            .collect::<Vec<_>>()
                    );
                    result
                        .sessions
                        .extend(listed.sessions.into_iter().map(|mut row| {
                            row.host_label = self.routing.host_label(&row.daemon_instance_id);
                            row
                        }));
                }
                Err(reason) => {
                    log::info!(
                        target: LOG_CROSS_HOST_LISTING,
                        "ListProjectSessions: host {peer} did not answer: {reason}"
                    );
                    result.unreachable_hosts.push(UnreachableHost {
                        daemon_instance_id: peer,
                        reason,
                    });
                }
            }
        }
        log::debug!(
            target: LOG_CROSS_HOST_LISTING,
            "the cross-host listing collected {} session(s) from {} peer(s), {} unreachable: {:?}",
            result.sessions.len(),
            result.sessions.iter().map(|row| row.daemon_instance_id.as_str()).collect::<std::collections::BTreeSet<_>>().len(),
            result.unreachable_hosts.len(),
            result
                .unreachable_hosts
                .iter()
                .map(|host| (host.daemon_instance_id.as_str(), host.reason.as_str()))
                .collect::<Vec<_>>()
        );
        result
    }
}

/// `peer`'s own sessions of the project — `request` addressed at it — or why it gave none.
async fn ask_for_sessions(
    routing: &PeerRouting,
    request: &ExecuteToolRequest,
    peer: &str,
) -> Result<ListProjectSessionsResult, String> {
    let addressed = ExecuteToolRequest {
        daemon_instance_id: peer.to_string(),
        ..request.clone()
    };
    let answered: ExecuteToolResponse = routing
        .rpc_served_by_peer(EXEC_TOOL_SERVICE, "ExecuteTool", peer, &addressed)
        .await
        .map_err(|status| status.message().to_string())?
        .ok_or_else(|| format!("host {peer} routes to this daemon"))?;
    if answered.is_error {
        return Err(answered.error_message);
    }
    serde_json::from_str(&answered.result_json)
        .map_err(|e| format!("its answer is not a session list: {e}"))
}
