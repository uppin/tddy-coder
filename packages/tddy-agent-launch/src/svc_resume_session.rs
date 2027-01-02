use tddy_service_interface::proto::session::ResumeMode;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_session_split::service_util;

use crate::svc_start_claude_cli_session::ToolSessionHostRegistration;

use crate::svc_start_session_core::ToolSpawnPlan;
use crate::svc_start_session_core::ToolSpawnPurpose;

use std::path::PathBuf;

use crate::session_coordinate_handlers::bridge_conn_resume_response;

use tddy_core::read_session_metadata_on;

use crate::harness_from_spec::{recorded_session_launch, SessionLaunch};

use tddy_core::session_lifecycle::unified_session_dir_path;

use tddy_core::session_lifecycle::validate_session_id_segment;

use tddy_rpc::Status;

use tddy_service_interface::proto::session::ResumeSessionResponse;

use tddy_rpc::Response;

use tddy_service_interface::proto::session::ResumeSessionRequest;

use crate::launch_ports::LaunchSessions;
use crate::tool_session_route::resumed_tool_session_route_json;
use tddy_daemon_kernel::daemon_identity::local_instance_id_for_config;
use tddy_daemon_kernel_config::livekit_creds::livekit_creds_from_config;
use tddy_rpc::Request;

impl LaunchSessions {
    pub async fn resume_session_at_session_coordinate(
        &self,
        request: Request<ResumeSessionRequest>,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        let req = request.into_inner();
        self.resume_session_reporting_to(
            req,
            &AttachmentProgressSink::discarding(),
            ResumeMode::Resume,
        )
        .await
    }

    /// [`Self::resume_session_at_session_coordinate`], reporting each slow step of the resume to
    /// `progress` as it runs (`#live-truth` 2/5). `REATTACH_ONLY` re-attaches a living tmux
    /// session and refuses anything else — it never relaunches the agent.
    pub async fn resume_session_reporting_to(
        &self,
        req: ResumeSessionRequest,
        progress: &AttachmentProgressSink,
        mode: ResumeMode,
    ) -> Result<Response<ResumeSessionResponse>, Status> {
        let github_user = (self.user_resolver)(&req.session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        let os_user = &self
            .config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))?;
        // A locked vault is asked for once, up front, so the resume resolves its account against
        // an open one (`#vault-prompt` 5/5).
        self.settle_vault_before_resume(&req.session_token, &req.session_id)
            .await?;
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        validate_session_id_segment(&req.session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;
        self.session_closes.refuse_while_closing(&req.session_id)?;
        let session_dir = unified_session_dir_path(&sessions_base, &req.session_id);
        let mut metadata = read_session_metadata_on(&*self.fs, &session_dir)
            .map_err(|_| Status::not_found("session not found"))?;
        // A session of a soft-deleted project is kept on disk, but does not run again until the
        // project is restored.
        if let Some(projects_dir) = tddy_daemon_kernel::user_paths::projects_path_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        ) {
            tddy_projects::project_storage::refuse_if_project_deleted(
                &*self.fs,
                &projects_dir,
                &metadata.project_id,
            )?;
        }
        if tddy_core::clear_a_paused_mark(&mut metadata) {
            tddy_core::session_metadata::write_session_metadata_on(
                &*self.fs,
                &session_dir,
                &metadata,
            )
            .map_err(|e| Status::internal(format!("cannot clear the paused mark: {e}")))?;
        }
        // `legacy_connect` selects the previous many-call path for a resume on a target;
        // a recorded host session has no target to connect to (#host-launch 3/5).
        crate::start_request_checks::refuse_legacy_connect_without_a_target(
            metadata.target.is_some(),
            req.legacy_connect,
        )?;
        self.settle_a_resumed_home_sessions_worktree(os_user, &mut metadata)
            .await?;
        // An orchestrator that predates the work queue receives its empty queue when it next runs
        // (`#workqueue` 5/14); any other session is left as it is.
        crate::svc_start_session_core::give_the_session_its_queue(&self.fs, &session_dir, false)
            .map_err(|e| {
                Status::internal(format!("cannot create the session's work queue: {e}"))
            })?;

        // How the session resumes is read from the session type it records, as this host declares
        // it: every CLI agent through the one spec-driven launch, a no-agent session by re-provisioning
        // its jail, and a `tddy_coder` session by respawning its recorded tool.
        let launch = recorded_session_launch(
            &self.coding_agents,
            metadata.session_type.as_deref(),
            metadata.tool.as_deref(),
        )?;
        // `REATTACH_ONLY` re-attaches a living tmux session and relaunches nothing: only a CLI
        // session whose agent runs in tmux has one to re-attach, and whether it still lives is
        // the resume path's own probe. Every other session is refused before anything is
        // re-wired — a jail is relaunched, a tool session is respawned, a session without a
        // tmux session has nothing to attach to.
        if mode == ResumeMode::ReattachOnly
            && (!matches!(launch, SessionLaunch::AgentCli(_))
                || metadata.sandbox == Some(true)
                || metadata.tmux_session.is_none())
        {
            return Err(Status::failed_precondition(
                "a re-attach-only resume re-attaches a living tmux session and launches no agent; this session has no tmux session to re-attach",
            ));
        }
        if let SessionLaunch::AgentCli(kind) = launch {
            // The daemon host dials the plain-ssh target itself before the resume re-wires
            // anything (`#key-unlock` 6/7): its connection key is settled as the session's OS user
            // first. A resume always has someone to ask — the start's fail-fast rule is a start's,
            // not a resume's — and a reconnect of a session that still runs gives the owner the
            // mid-session wait, a resume the start wait.
            let prompting = match self.askpass.as_ref().map(|askers| askers.key.as_ref()) {
                Some(asker) => tddy_ssh_key_api::api::KeyPrompting::AskOperator {
                    operator: &github_user,
                    asker,
                    wait: if mode == ResumeMode::ReattachOnly {
                        tddy_ssh_key_api::api::PromptWait::MidSession
                    } else {
                        tddy_ssh_key_api::api::PromptWait::AtStart
                    },
                    context: tddy_ssh_key_api::api::PromptContext {
                        session_id: Some(req.session_id.clone()),
                        operation: tddy_ssh_key_api::api::KeyOperation::TargetConnection,
                    },
                },
                None => tddy_ssh_key_api::api::KeyPrompting::FailFast,
            };
            self.settle_the_target_connection_key(
                metadata.target.as_ref(),
                os_user,
                prompting,
                &self.the_daemon_host_key_loading(),
            )
            .await?;
            // A resumed orchestrator watches its project's trunk again (`#orchestra` 5/9).
            let orchestrator_project = metadata
                .session_role
                .as_deref()
                .is_some_and(tddy_core::session_metadata::is_orchestrator_role)
                .then(|| metadata.project_id.clone());
            // A sandboxed session resumes in its jail and never on the host's PTY.
            let resumed = if metadata.sandbox == Some(true) {
                self.resume_sandboxed_cli_harness(kind, os_user, &req, &session_dir, metadata)
                    .await
            } else {
                self.resume_cli_harness(
                    kind,
                    os_user,
                    &req,
                    &sessions_base,
                    metadata,
                    &crate::opencode_cli_spawn::resume::ResumeReporting { progress, mode },
                )
                .await
            };
            if let (Ok(_), Some(project_id)) = (&resumed, orchestrator_project) {
                self.host.orchestrator_running(
                    os_user,
                    &project_id,
                    &req.session_id,
                    &req.session_token,
                );
            }
            return bridge_conn_resume_response(resumed);
        }

        // --- no-agent branch: re-provision jail when sandboxed, no LiveKit ---
        if launch == SessionLaunch::NoAgent {
            if metadata.sandbox == Some(true)
                && self
                    .workspace_sandboxes
                    .get(&req.session_id)
                    .await
                    .is_none()
            {
                self.split_sessions
                    .provision_workspace_tool_sandbox(&sessions_base, &req.session_id)
                    .await?;
            }
            return Ok(Response::new(ResumeSessionResponse {
                session_id: req.session_id,
                ..Default::default()
            }));
        }

        let repo_path = metadata
            .repo_path
            .as_ref()
            .map(PathBuf::from)
            .unwrap_or_else(|| session_dir.clone());
        let repo_path = if repo_path.exists() {
            repo_path
        } else {
            session_dir.clone()
        };
        let tool_path = metadata
            .tool
            .clone()
            .ok_or_else(|| Status::failed_precondition("session has no recorded tool path"))?;
        let livekit =
            livekit_creds_from_config(&self.config, &local_instance_id_for_config(&self.config))
                .ok_or_else(|| Status::failed_precondition("LiveKit not configured"))?;
        let os_user = os_user.to_string();
        // The spawn closure below takes ownership; the presenter observer started afterwards needs
        // the same user to resolve the session's label from its sessions directory.
        let observer_os_user = os_user.clone();
        let (resume_agent, resume_recipe) = service_util::resume_agent_and_recipe(&metadata);
        // A resumed session's agent is resolved the same way a starting one's is, so an assistant
        // this daemon defined still reaches the child as a def it can build a backend from.
        let resume_agent_def: Option<String> = match resume_agent.as_deref() {
            Some(name) => self
                .agent_roster
                .agent_def_for_spawn(name, &github_user)
                .await?
                .as_ref()
                .map(serde_json::to_string)
                .transpose()
                .map_err(|e| Status::internal(format!("failed to serialize agent def: {e}")))?,
            None => None,
        };
        // A session started on a provider account resumes on it: the account its start recorded is
        // re-resolved against the owner's vault as it stands now, and a refusal resumes nothing.
        let provider_route_json = resumed_tool_session_route_json(
            &*self.fs,
            &self.host.session_account_access(&req.session_token),
            Some(&*self.coding_agents),
            resume_agent.as_deref().unwrap_or_default(),
            &session_dir,
        )?;
        // One resolution for the project this session belongs to, as on start; a project that no
        // longer resolves resumes the session under the checkout's own identity, with the reason
        // logged. Only the commit pairs go to the child — never the account's token.
        let identity = self.host.session_identity(
            &os_user,
            &req.session_id,
            &metadata.project_id,
            &req.session_token,
        );
        let git_environment = identity.git_environment;
        // The session registers again on its user's host-session socket — the same socket it used
        // before — so it answers from the refreshed assignments and the token this resume carries.
        let host_session_socket = self
            .register_tool_session_on_host_socket(ToolSessionHostRegistration {
                os_user: &os_user,
                session_id: &req.session_id,
                project_id: &metadata.project_id,
                recipe: resume_recipe.as_deref(),
                model: None,
                account_access: self.host.session_account_access(&req.session_token),
                github_credential: identity.github_credential,
                ssh_key: identity.ssh_key,
            })
            .await;
        let spawned = self
            .spawn_tddy_coder(ToolSpawnPlan {
                purpose: ToolSpawnPurpose::Resume,
                os_user,
                tool_path,
                repo_path,
                livekit,
                resume_session_id: Some(req.session_id.clone()),
                new_session_id: None,
                project_id: Some(metadata.project_id.clone()).filter(|id| !id.is_empty()),
                agent: resume_agent,
                agent_def_json: resume_agent_def,
                provider_route_json,
                recipe: resume_recipe,
                work_queue_parent: None,
                work_item_id: None,
                model: None,
                host_session_socket,
                git_environment,
            })
            .await;
        let result = self.tool_session_spawned(&req.session_id, spawned).await?;
        self.maybe_spawn_presenter_observer(
            &observer_os_user,
            &result.session_id,
            result.grpc_port,
        );
        Ok(Response::new(ResumeSessionResponse {
            session_id: result.session_id,
            livekit_room: result.livekit_room,
            livekit_url: result.livekit_url,
            livekit_server_identity: result.livekit_server_identity,
            ..Default::default()
        }))
    }

    /// The streamed resume (`#live-truth` 2/5): the resume runs as a task reporting to
    /// `progress_tx` as the start-shaped events the progress sink emits, and the task's own
    /// result is the unary resume's outcome, for the serving layer to end the stream with.
    pub fn spawn_resume_reporting_to(
        &self,
        req: ResumeSessionRequest,
        mode: ResumeMode,
        progress_tx: tokio::sync::mpsc::UnboundedSender<
            Result<tddy_service_interface::proto::session::StartSessionEvent, tddy_rpc::Status>,
        >,
    ) -> tokio::task::JoinHandle<Result<Response<ResumeSessionResponse>, tddy_rpc::Status>> {
        let service = self.clone();
        tokio::spawn(async move {
            let sink = AttachmentProgressSink::streaming(progress_tx);
            let resumed = service.resume_session_reporting_to(req, &sink, mode).await;
            drop(sink);
            resumed
        })
    }
}
