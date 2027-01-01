//! Family L — [`tddy_tool_engine::exec_tool_service::ExecToolHandler`], answered by
//! [`ExecToolRpcHandler`].

use super::path_guard::reject_exec_tool_path_traversal;
use super::result_frames::exec_tool_result_frames;
use super::role_guard::reject_refused_local_exec_tool;
use super::{home_caller_confirmation::forwarding_daemon, ExecToolRpcHandler};
use async_trait::async_trait;
use prost::Message as _;
use tddy_core::session_lifecycle::{unified_session_dir_path, validate_session_id_segment};
use tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel_api::api::peer_forwarding::PeerRoute;
use tddy_host_service::peer_forwarding::PeerForwarding;
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::exec_tools::{
    ApprovalRequest, ApprovalResponse, ConversationWorktreeRequest, ConversationWorktreeResponse,
    ExecuteToolChunk, ExecuteToolRequest, ExecuteToolResponse, ListExecToolsRequest,
    ListExecToolsResponse, ListSessionToolCallsRequest, ListSessionToolCallsResponse,
    ToolCallInfo as ExecToolCallInfo, ToolDef as ExecToolDef,
};
use tddy_service_interface::proto::exec_tools::{
    ExecuteToolChunk as ConnExecuteToolChunk, ExecuteToolRequest as ConnExecuteToolRequest,
    ExecuteToolResponse as ConnExecuteToolResponse,
    ListExecToolsResponse as ConnListExecToolsResponse,
    ListSessionToolCallsResponse as ConnListSessionToolCallsResponse,
};
use tddy_session_lifecycle::connection_service::{
    authorize_exec_tool_caller, resolve_exec_tool_worktree, run_conversation_worktree_op, wire_same,
};
use tddy_tool_engine::EXEC_TOOL_SERVICE;
use tddy_worktree_service_api::api::stream::MpscResultStream;

#[async_trait]
impl tddy_tool_engine::exec_tool_service::ExecToolHandler for ExecToolRpcHandler {
    async fn execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<ExecuteToolResponse>, Status> {
        // An agent renewing its own token is answered here, never routed (`agent_token_renewal`).
        if super::agent_token_renewal::is_reserved_renewal_call(&request.get_ref().tool_name) {
            return self.renew_agent_session_token(request).map(Response::new);
        }
        // The relay's internal names are never tools (n5): see `serve_relay_call`.
        if tddy_session_activity_rules::notification_relay::is_relay_tool(
            &request.get_ref().tool_name,
        ) || tddy_work_queue_rules::sync_wire::is_queue_sync_tool(&request.get_ref().tool_name)
        {
            return self.serve_relay_call(request).await.map(Response::new);
        }
        let (forwarded_by, req) = (forwarding_daemon(request.metadata()), request.into_inner());
        let answered = self.answer_execute_tool(req.clone(), forwarded_by).await?;
        // Every answer to a watching orchestrator carries what its watches matched
        // (`#activity-wake` 2/3).
        Ok(Response::new(self.with_watch_events(&req, answered).await))
    }

    /// Server-streaming sibling of [`Self::execute_tool`], carrying the same result in bounded
    /// frames.
    ///
    /// The unary call returns `result_json` as one string; over LiveKit anything past
    /// `MAX_CHUNK_FRAME_BYTES` is chunk-framed, and one lost chunk frame wedges the call with no
    /// error at all (`docs/ft/coder/rpc-multi-transport.md`). A `Read` of a large file crosses that
    /// on day one of a split session, so the split path streams instead — routing, auth and worktree
    /// resolution are shared with the unary handler so the two cannot drift.
    async fn stream_execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<MpscResultStream<ExecuteToolChunk>>, Status> {
        self.rpc_activity.record();
        let (forwarded_by, req) = (forwarding_daemon(request.metadata()), request.into_inner());
        super::notification_relay::refuse_a_relay_name_on_a_stream(&req.tool_name)?;
        // An app debug tool call is never forwarded to or from a peer (`#app-debug` n1): refused,
        // audited, here — the same refusal the unary path gives ahead of its forward.
        self.refuse_a_peer_addressed_app_debug_call(&req).await?;
        let req_conn = wire_same::<ExecuteToolRequest, ConnExecuteToolRequest>(&req)?;

        if let PeerRoute::Forward { peer_instance_id } = self
            .peer_routing
            .classify_addressed_daemon_route("StreamExecuteTool", &req.daemon_instance_id)?
        {
            log::info!(
                "StreamExecuteTool: forwarding stream to remote daemon_instance_id={peer_instance_id}"
            );
            let slot = self.peer_routing.common_room_slot("StreamExecuteTool")?;
            // A forwarded stream that stalls terminates as an *error*, so a truncated tool result
            // can never reach the caller looking complete.
            let mut conn_rx = tddy_daemon_kernel_api::api::peer_calls::forward_stream_execute_tool(
                slot,
                &peer_instance_id,
                &req_conn,
            )
            .await?;
            let (tx, rx) =
                tokio::sync::mpsc::unbounded_channel::<Result<ExecuteToolChunk, Status>>();
            tokio::spawn(async move {
                while let Some(frame) = conn_rx.recv().await {
                    let out = frame.and_then(|chunk| {
                        wire_same::<ConnExecuteToolChunk, ExecuteToolChunk>(&chunk)
                    });
                    if tx.send(out).is_err() {
                        break;
                    }
                }
            });
            return Ok(Response::new(MpscResultStream::from(rx)));
        }

        // See the unary handler: auth first, because the hosted-clone branch resolves no worktree of
        // this daemon's and would otherwise be reachable with no credential at all.
        authorize_exec_tool_caller(&self.config, &self.user_resolver, &req_conn)?;

        // A session this daemon holds an agent clone for is served by the read/write split, from a
        // checkout that is not in this daemon's own sessions base.
        let response = match self.local_exec_tools.hosted_clone_for(&req.session_id) {
            Some(clone) => {
                reject_exec_tool_path_traversal(&req.tool_name, &req.args_json)?;
                self.local_exec_tools
                    .run_hosted_clone_tool(&req_conn, &clone)
                    .await
            }
            None => match self
                .serve_project_home_for_caller_held_elsewhere(&req_conn, forwarded_by.as_deref())
                .await?
            {
                Some(answered) => answered,
                None => {
                    let (sessions_base, worktree_root) = resolve_exec_tool_worktree(
                        self.fs.as_ref(),
                        &self.config,
                        &self.user_resolver,
                        self.user_dirs.as_ref(),
                        &self.tddy_data_dir,
                        &req_conn,
                    )?;
                    let access = self.project_home_host.path_access.as_ref();
                    reject_refused_local_exec_tool(&self.fs, access, &sessions_base, &req)?;
                    self.run_locally(&req_conn, &sessions_base, &worktree_root)
                        .await?
                }
            },
        };

        // The result is already complete in memory, so every frame can be queued now: the stream
        // exists to bound each frame's size, not to interleave with the tool's execution.
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel::<Result<ExecuteToolChunk, Status>>();
        for frame in exec_tool_result_frames(response) {
            if tx
                .send(Ok(wire_same::<ConnExecuteToolChunk, ExecuteToolChunk>(
                    &frame,
                )?))
                .is_err()
            {
                break;
            }
        }
        Ok(Response::new(MpscResultStream::from(rx)))
    }

    async fn list_exec_tools(
        &self,
        request: Request<ListExecToolsRequest>,
    ) -> Result<Response<ListExecToolsResponse>, Status> {
        let req = request.into_inner();

        // Route BEFORE auth so a relay (which has no local user table) can forward.
        let requested_daemon = req.daemon_instance_id.trim();
        if !requested_daemon.is_empty() {
            let local_id = local_instance_id_for_config(&self.config);
            let eligible_rows = self
                .peer_routing
                .eligible_daemon_source()
                .list_eligible_daemons();
            let eligible_ids: Vec<String> = eligible_rows
                .iter()
                .map(|e| e.instance_id.0.clone())
                .collect();
            match tddy_daemon_kernel_api::api::peer_forwarding::classify_peer_route(
                &local_id,
                requested_daemon,
                &eligible_ids,
            ) {
                Err(msg) => {
                    log::info!("ListExecTools: rejected daemon routing: {}", msg);
                    return Err(Status::invalid_argument(msg));
                }
                Ok(tddy_daemon_kernel_api::api::peer_forwarding::PeerRoute::Forward {
                    peer_instance_id,
                }) => {
                    log::info!(
                        "ListExecTools: forwarding RPC to remote daemon_instance_id={}",
                        peer_instance_id
                    );
                    let slot = self.peer_routing.common_room_livekit_room().ok_or_else(|| {
                        Status::failed_precondition(
                            "cannot forward ListExecTools: this process has no LiveKit common-room connection",
                        )
                    })?;
                    let body = req.encode_to_vec();
                    let out = slot
                        .forward_to_peer(
                            &peer_instance_id,
                            "exec_tools.ExecToolService",
                            "ListExecTools",
                            body,
                        )
                        .await?;
                    let inner = ConnListExecToolsResponse::decode(out.as_slice()).map_err(|e| {
                        Status::internal(format!("decode ListExecToolsResponse: {e}"))
                    })?;
                    return Ok(Response::new(wire_same(&inner)?));
                }
                Ok(tddy_daemon_kernel_api::api::peer_forwarding::PeerRoute::Local) => {
                    // Fall through to local execution below.
                }
            }
        }

        // Minimal auth, then the set a session-scoped caller's agent is offered.
        let tools = self
            .offered_catalog(&req.session_token, &req.session_id)
            .await?;
        Ok(Response::new(ListExecToolsResponse {
            tools: tools
                .into_iter()
                .map(|t| ExecToolDef {
                    name: t.name,
                    description: t.description,
                    input_schema_json: t.input_schema_json,
                })
                .collect(),
        }))
    }

    async fn list_session_tool_calls(
        &self,
        request: Request<ListSessionToolCallsRequest>,
    ) -> Result<Response<ListSessionToolCallsResponse>, Status> {
        self.rpc_activity.record();
        let req = request.into_inner();

        // Route BEFORE session lookup so a relay can forward.
        let requested_daemon = req.daemon_instance_id.trim();
        if !requested_daemon.is_empty() {
            let local_id = local_instance_id_for_config(&self.config);
            let eligible_rows = self
                .peer_routing
                .eligible_daemon_source()
                .list_eligible_daemons();
            let eligible_ids: Vec<String> = eligible_rows
                .iter()
                .map(|e| e.instance_id.0.clone())
                .collect();
            match tddy_daemon_kernel_api::api::peer_forwarding::classify_peer_route(
                &local_id,
                requested_daemon,
                &eligible_ids,
            ) {
                Err(msg) => {
                    log::info!("ListSessionToolCalls: rejected daemon routing: {}", msg);
                    return Err(Status::invalid_argument(msg));
                }
                Ok(tddy_daemon_kernel_api::api::peer_forwarding::PeerRoute::Forward {
                    peer_instance_id,
                }) => {
                    log::info!(
                        "ListSessionToolCalls: forwarding RPC to remote daemon_instance_id={}",
                        peer_instance_id
                    );
                    let slot = self.peer_routing.common_room_livekit_room().ok_or_else(|| {
                        Status::failed_precondition(
                            "cannot forward ListSessionToolCalls: this process has no LiveKit common-room connection",
                        )
                    })?;
                    let body = req.encode_to_vec();
                    let out = slot
                        .forward_to_peer(
                            &peer_instance_id,
                            "exec_tools.ExecToolService",
                            "ListSessionToolCalls",
                            body,
                        )
                        .await?;
                    let inner =
                        ConnListSessionToolCallsResponse::decode(out.as_slice()).map_err(|e| {
                            Status::internal(format!("decode ListSessionToolCallsResponse: {e}"))
                        })?;
                    return Ok(Response::new(wire_same(&inner)?));
                }
                Ok(tddy_daemon_kernel_api::api::peer_forwarding::PeerRoute::Local) => {
                    // Fall through to local execution below.
                }
            }
        }

        // Authenticate caller.
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;

        // Validate session ID segment to prevent path traversal.
        validate_session_id_segment(&req.session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;

        // Resolve the sessions base path.
        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;

        let session_dir = unified_session_dir_path(&sessions_base, &req.session_id);

        let records =
            tddy_tool_engine::tool_call_log::read_tool_calls_on(self.fs.as_ref(), &session_dir)
                .unwrap_or_default();

        let tool_calls: Vec<ExecToolCallInfo> = records
            .into_iter()
            .map(|r| ExecToolCallInfo {
                task_id: r.task_id,
                tool_name: r.tool_name,
                args_json: r.args_json,
                result_json: r.result_json,
                is_error: r.is_error,
                error_message: r.error_message,
                job_running: r.job_running,
                created_unix_ms: r.created_unix_ms,
            })
            .collect();

        Ok(Response::new(ListSessionToolCallsResponse { tool_calls }))
    }

    /// `Pull` and `Remove` on a subagent conversation's worktree. Authorized exactly like
    /// `ExecuteTool`, and the conversation worktree is resolved *under* the token-resolved session
    /// worktree, so a conversation id can only ever name a directory inside the caller's own
    /// session.
    async fn conversation_worktree(
        &self,
        request: Request<ConversationWorktreeRequest>,
    ) -> Result<Response<ConversationWorktreeResponse>, Status> {
        self.rpc_activity.record();
        let req = request.into_inner();

        // Route BEFORE session lookup so a relay (which has no local sessions) can forward.
        if let Some(answered) = self
            .peer_routing
            .rpc_served_by_peer(
                EXEC_TOOL_SERVICE,
                "ConversationWorktree",
                &req.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }

        // The same credential and the same session lookup as `ExecuteTool`: only the tool name is
        // absent, and nothing on this path reads it.
        let as_exec_tool = ConnExecuteToolRequest {
            session_token: req.session_token.clone(),
            session_id: req.session_id.clone(),
            daemon_instance_id: req.daemon_instance_id.clone(),
            ..Default::default()
        };
        authorize_exec_tool_caller(&self.config, &self.user_resolver, &as_exec_tool)?;
        let op = req
            .op
            .ok_or_else(|| Status::invalid_argument("ConversationWorktree carries no operation"))?;
        let (_sessions_base, worktree_root) = resolve_exec_tool_worktree(
            self.fs.as_ref(),
            &self.config,
            &self.user_resolver,
            self.user_dirs.as_ref(),
            &self.tddy_data_dir,
            &as_exec_tool,
        )?;
        let source = self
            .local_exec_tools
            .conversation_worktrees()
            .ok_or_else(|| {
                Status::failed_precondition(
                    "this host has no conversation worktree source installed, so a \
                     ConversationWorktree request cannot be served",
                )
            })?;
        let conversations = source.of_session(
            crate::resolved_git(&self.git)?,
            std::sync::Arc::clone(&self.fs),
            &worktree_root,
            &req.session_id,
        );
        let result_json =
            run_conversation_worktree_op(conversations.as_ref(), &req.conversation_id, op).await?;
        Ok(Response::new(ConversationWorktreeResponse { result_json }))
    }
    /// A headless coding agent's permission request, held open until its conversation answers it.
    ///
    /// Routed and authenticated as `ExecuteTool` is: the conversation's route lives on the daemon that
    /// launched it, and the credential must resolve to a user here. The route then decides whether
    /// this caller owns the conversation; an approval it refuses is a `PermissionDenied`, never an
    /// allow. A timeout or a rejection is an answer of `allow: false`.
    async fn request_approval(
        &self,
        request: Request<ApprovalRequest>,
    ) -> Result<Response<ApprovalResponse>, Status> {
        self.rpc_activity.record();
        let req = request.into_inner();

        // Route BEFORE auth, as `ExecuteTool` does, so a relay can forward the approval.
        if let Some(answered) = self
            .peer_routing
            .rpc_served_by_peer(
                EXEC_TOOL_SERVICE,
                "RequestApproval",
                &req.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(Response::new(answered));
        }

        // The same credential check as `ExecuteTool`; only the tool fields are absent.
        let as_exec_tool = ConnExecuteToolRequest {
            session_token: req.session_token.clone(),
            session_id: req.session_id.clone(),
            daemon_instance_id: req.daemon_instance_id.clone(),
            ..Default::default()
        };
        authorize_exec_tool_caller(&self.config, &self.user_resolver, &as_exec_tool)?;

        // Fail closed: a daemon with no routes answers no approval.
        let routes = self
            .approval_routes
            .as_ref()
            .ok_or_else(|| Status::failed_precondition("this daemon has no approval routes"))?;
        let input: serde_json::Value = serde_json::from_str(&req.input_json).map_err(|e| {
            Status::invalid_argument(format!("the approval's input is not JSON: {e}"))
        })?;
        let granted = routes
            .request(
                &req.conversation_id,
                &req.session_id,
                &req.session_token,
                &req.tool_name,
                &input,
            )
            .await
            .map_err(Status::permission_denied)?;
        Ok(Response::new(ApprovalResponse {
            allow: granted,
            message: if granted {
                String::new()
            } else {
                "the permission was not granted".to_string()
            },
        }))
    }
}

impl ExecToolRpcHandler {
    /// `ExecuteTool`'s answer to `req`, before any watch events are attached: forwarded to the
    /// peer it names, served for a hosted clone or a caller held elsewhere, or run here.
    async fn answer_execute_tool(
        &self,
        req: ExecuteToolRequest,
        forwarded_by: Option<String>,
    ) -> Result<ExecuteToolResponse, Status> {
        self.rpc_activity.record();
        let req_conn = wire_same::<ExecuteToolRequest, ConnExecuteToolRequest>(&req)?;

        // An app debug tool is never forwarded to or from a peer: its gate decides here, and a
        // call addressed at another daemon is refused before any forward (`#app-debug` n1).
        self.refuse_a_peer_addressed_app_debug_call(&req).await?;

        // Route BEFORE session lookup so a relay (which has no local sessions) can forward.
        if let Some(answered) = self
            .peer_routing
            .rpc_served_by_peer(
                EXEC_TOOL_SERVICE,
                "ExecuteTool",
                &req.daemon_instance_id,
                &req,
            )
            .await?
        {
            return Ok(answered);
        }

        // Auth before *any* worktree is chosen, because the hosted-clone branch below chooses one
        // that is not this daemon's and proxies its mutations under the clone's own credential.
        authorize_exec_tool_caller(&self.config, &self.user_resolver, &req_conn)?;

        // A session this daemon holds an *agent clone* for lives on another daemon, so the ordinary
        // "resolve the worktree from my own sessions base" would find nothing. Checked before that
        // resolution rather than after it, so the read/write split is what answers rather than a
        // not-found for a session that legitimately is not here.
        if let Some(clone) = self.local_exec_tools.hosted_clone_for(&req.session_id) {
            reject_exec_tool_path_traversal(&req.tool_name, &req.args_json)?;
            let answered = self
                .local_exec_tools
                .run_hosted_clone_tool(&req_conn, &clone)
                .await;
            return wire_same::<ConnExecuteToolResponse, ExecuteToolResponse>(&answered);
        }

        // A project-home tool called by a session another host holds — forwarded here by that
        // host — has no session here to resolve; its caller is confirmed at its owner instead.
        if let Some(answered) = self
            .serve_project_home_for_caller_held_elsewhere(&req_conn, forwarded_by.as_deref())
            .await?
        {
            return wire_same::<ConnExecuteToolResponse, ExecuteToolResponse>(&answered);
        }

        let (sessions_base, worktree_root) = resolve_exec_tool_worktree(
            self.fs.as_ref(),
            &self.config,
            &self.user_resolver,
            self.user_dirs.as_ref(),
            &self.tddy_data_dir,
            &req_conn,
        )?;
        let access = self.project_home_host.path_access.as_ref();
        reject_refused_local_exec_tool(&self.fs, access, &sessions_base, &req)?;
        let response = self
            .run_locally(&req_conn, &sessions_base, &worktree_root)
            .await?;
        wire_same::<ConnExecuteToolResponse, ExecuteToolResponse>(&response)
    }
}
