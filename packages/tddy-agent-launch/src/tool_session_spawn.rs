use tddy_session_split::service_util;

use crate::svc_start_claude_cli_session::ToolSessionHostRegistration;

use crate::svc_start_session_core::ToolSpawnPurpose;

use crate::svc_start_session_core::ToolSpawnPlan;

use tddy_session_files_api::api::attachment_progress::AttachmentMaterialization;

use tddy_daemon_kernel_config::livekit_creds::LiveKitCreds;
use tddy_projects::project_storage;
use tddy_spawn::{spawn_worker, spawner};
use tddy_spawn_api::api::session_spawn::SpawnResult;
use uuid::Uuid;

use crate::conversation_spawn::recipe_enables_conversation_spawn;

use tddy_daemon_kernel::trim_to_option;

use std::path::Path;

use tddy_rpc::Status;

use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;

use crate::launch_ports::LaunchSessions;
use crate::session_provider_route::session_route_sources;
use crate::tool_process_tab::{SpawnedToolChild, ToolBackend};
use crate::tool_session_route::tool_session_route_json;
use tddy_service_interface::proto::session::StartSessionRequest;

impl LaunchSessions {
    pub(super) async fn spawn_tool_session(
        &self,
        req: StartSessionRequest,
        progress: &AttachmentProgressSink,
        os_user: &str,
        agent_def: Option<tddy_discovery_api::api::agent_def::SpecializedAgentDef>,
        livekit: LiveKitCreds,
        project: &project_storage::ProjectData,
    ) -> Result<SpawnResult, Status> {
        log::debug!("StartSession: entering spawn_blocking session_id=new");
        let os_user = os_user.to_string();
        // The spawn closure below takes ownership; the presenter observer started afterwards needs
        // the same user to resolve the session's label from its sessions directory.
        let observer_os_user = os_user.clone();
        let tool_path = req.tool_path.clone();
        let repo_path = Path::new(&project.main_repo_path).to_path_buf();
        let livekit = livekit.clone();
        let pid_for_spawn = project.project_id.clone();
        let agent_for_spawn = trim_to_option(&req.agent);
        // A spawned `tddy-coder` resolves `--agent` against the builtins and `<tddyhome>/agents`
        // only; this daemon's registry is a source it cannot read. So the def this daemon already
        // resolved travels with the spawn as `--agent-def`, and the child creates its backend from
        // that rather than falling through to a different agent entirely.
        let agent_def_for_spawn: Option<String> = agent_def
            .as_ref()
            .map(serde_json::to_string)
            .transpose()
            .map_err(|e| Status::internal(format!("failed to serialize agent def: {e}")))?;
        let recipe_for_spawn = trim_to_option(&req.recipe);
        let work_queue_parent_for_spawn = trim_to_option(&req.work_queue_parent);
        // The planned node the surface that rendered Start-session named. Carried to the child as
        // `--stack-node-id`, which is what puts the association in its participant metadata (D37).
        let work_item_id_for_spawn = trim_to_option(&req.work_item_id);
        let model_for_spawn = trim_to_option(&req.model);
        // The route the session runs on, resolved before anything is created: a refusal (a locked
        // vault, an agent that cannot run on an account) starts nothing.
        let provider_route_json = tool_session_route_json(
            &self.host.session_account_access(&req.session_token),
            Some(&*self.coding_agents),
            agent_for_spawn.as_deref().unwrap_or_default(),
            &session_route_sources(&req),
            model_for_spawn.as_deref().unwrap_or_default(),
        )?;
        // Every tool session reaches the daemon over its OS user's host-session socket, whatever its
        // recipe — that is how its agent's PR tools get the project account's token. The coder
        // names itself to the socket by its `--session-id`, which is therefore fixed before the
        // spawn, so the registration below and the flag the child is given agree on it.
        let tool_session_id = Uuid::now_v7().to_string();
        let enable_conversation_spawn = recipe_for_spawn
            .as_deref()
            .map(recipe_enables_conversation_spawn)
            .unwrap_or(false);
        // The work item's files ride every start that names the item — appended below the surface,
        // so the web dialog, the agent's spawn tool and any future one deliver the same child.
        let req = self.start_request_with_work_item_files(&req).await?;
        let attachments = req.attachments.clone();
        if enable_conversation_spawn || !attachments.is_empty() {
            let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
                &os_user,
                Some(&self.tddy_data_dir),
            )
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
            self.prepare_session_attachments(&AttachmentMaterialization {
                session_token: &req.session_token,
                os_user: &os_user,
                sessions_base: &sessions_base,
                session_id: &tool_session_id,
                attachments: &attachments,
                progress,
            })
            .await?;
        }
        crate::start_request_checks::record_requested_github_source(
            &*self.fs,
            &req,
            &tddy_core::session_lifecycle::unified_session_dir_path(
                &tddy_daemon_kernel::user_paths::sessions_base_for_user(
                    &os_user,
                    Some(&self.tddy_data_dir),
                )
                .ok_or_else(|| Status::internal("could not resolve sessions path"))?,
                &tool_session_id,
            ),
        )?;
        // The commit identity of the account this project acts as, and the handler that answers its
        // tools' token requests: one lookup over the project's assignments, the same one every other
        // session path makes. A project that does not resolve adds no pairs (logged) and the session
        // still starts under the checkout's own identity; its token requests are refused with the
        // resolver's words. Only the pairs reach the child's environment: the account's token never
        // does — it is asked for, per call, over the host-session socket.
        let identity = self.host.session_identity(
            &os_user,
            &tool_session_id,
            &pid_for_spawn,
            &req.session_token,
        );
        let git_environment = identity.git_environment;
        let host_session_socket = self
            .register_tool_session_on_host_socket(ToolSessionHostRegistration {
                os_user: &os_user,
                session_id: &tool_session_id,
                project_id: &pid_for_spawn,
                recipe: recipe_for_spawn.as_deref(),
                model: model_for_spawn.clone(),
                account_access: self.host.session_account_access(&req.session_token),
                github_credential: identity.github_credential,
                ssh_key: identity.ssh_key,
            })
            .await;
        let pre_session_id = Some(tool_session_id.clone());
        let spawned = self
            .spawn_tddy_coder(ToolSpawnPlan {
                purpose: ToolSpawnPurpose::Start,
                os_user,
                tool_path,
                repo_path,
                livekit,
                resume_session_id: None,
                new_session_id: pre_session_id,
                project_id: Some(pid_for_spawn),
                agent: agent_for_spawn,
                agent_def_json: agent_def_for_spawn,
                provider_route_json,
                recipe: recipe_for_spawn,
                work_queue_parent: work_queue_parent_for_spawn,
                work_item_id: work_item_id_for_spawn,
                model: model_for_spawn,
                host_session_socket,
                git_environment,
            })
            .await;
        let result = self.tool_session_spawned(&tool_session_id, spawned).await?;
        log::debug!(
            "StartSession: spawn returned, session_id={}",
            result.session_id
        );
        self.maybe_spawn_presenter_observer(
            &observer_os_user,
            &result.session_id,
            result.grpc_port,
        );
        Ok(result)
    }

    /// Spawn a `tddy-coder` child for a starting or resuming tool session, through whichever
    /// backend the config chooses: `tddy-supervisor`, or the forked spawn worker (or, without
    /// one, a direct spawn) on the blocking pool. Both run under the spawn deadline. The child's end
    /// is reported by whichever backend holds it.
    pub async fn spawn_tddy_coder(&self, plan: ToolSpawnPlan) -> Result<SpawnedToolChild, Status> {
        match self.spawn_backend.clone() {
            tddy_spawn::supervisor_client::SpawnBackendChoice::Supervisor { socket_path } => {
                self.spawn_tddy_coder_supervised(socket_path, plan).await
            }
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker => {
                self.spawn_tddy_coder_owned(plan).await
            }
        }
    }

    /// [`Self::spawn_tddy_coder`] through `tddy-supervisor` at `socket_path`, which holds the child.
    async fn spawn_tddy_coder_supervised(
        &self,
        socket_path: std::path::PathBuf,
        plan: ToolSpawnPlan,
    ) -> Result<SpawnedToolChild, Status> {
        let coder_log_yaml =
            spawner::coder_log_config_yaml_on(&*self.fs, self.config.coder_config_path.as_deref());
        let spawn_req = spawn_worker::build_spawn_request(
            &plan.os_user,
            &plan.tool_path,
            &self.tddy_data_dir,
            &plan.repo_path,
            &plan.livekit,
            plan.options(self.config.spawn_mouse),
            self.config.log.as_ref(),
            coder_log_yaml,
            spawner::StartupWatch::from_config(&self.config),
        );
        let tool = service_util::await_supervised_with_timeout(
            self.config.spawn_worker_request_timeout(),
            plan.purpose.supervisor_label(),
            tddy_spawn::child_exit::spawn_tool_via_supervisor(&*self.fs, &socket_path, &spawn_req),
        )
        .await?;
        Ok(SpawnedToolChild {
            tool,
            backend: ToolBackend::Supervisor { socket_path },
        })
    }

    /// [`Self::spawn_tddy_coder`] through the forked spawn worker, or a direct spawn without one, on
    /// the blocking pool: the child is a descendant of the daemon.
    async fn spawn_tddy_coder_owned(
        &self,
        plan: ToolSpawnPlan,
    ) -> Result<SpawnedToolChild, Status> {
        let spawn_client = self.spawn_client.clone();
        let spawn_mouse = self.config.spawn_mouse;
        let tddy_data_dir = self.tddy_data_dir.clone();
        let daemon_log = self.config.log.clone();
        let startup_watch = spawner::StartupWatch::from_config(&self.config);
        let coder_config_path = self.config.coder_config_path.clone();
        let purpose = plan.purpose;
        let fs = self.fs.clone();
        let tool = service_util::spawn_blocking_with_timeout(
            self.config.spawn_worker_request_timeout(),
            purpose.worker_label(),
            move || {
                if purpose == ToolSpawnPurpose::Start {
                    log::debug!(
                        "StartSession: spawn_blocking running, using_spawn_worker={}",
                        spawn_client.is_some()
                    );
                }
                let coder_log_yaml =
                    spawner::coder_log_config_yaml_on(&*fs, coder_config_path.as_deref());
                if let Some(ref client) = spawn_client {
                    let spawn_req = spawn_worker::build_spawn_request(
                        &plan.os_user,
                        &plan.tool_path,
                        &tddy_data_dir,
                        &plan.repo_path,
                        &plan.livekit,
                        plan.options(spawn_mouse),
                        daemon_log.as_ref(),
                        coder_log_yaml,
                        startup_watch,
                    );
                    client.spawn_tool(spawn_req)
                } else {
                    let (child_log_level, child_log_format) =
                        spawner::child_log_yaml_tuning(daemon_log.as_ref());
                    tddy_spawn::child_exit::spawn_tool_as_user(
                        &*fs,
                        &plan.os_user,
                        &plan.tool_path,
                        &tddy_data_dir,
                        &plan.repo_path,
                        &plan.livekit,
                        plan.options(spawn_mouse),
                        child_log_level.as_str(),
                        child_log_format.as_str(),
                        coder_log_yaml.as_deref(),
                        startup_watch,
                    )
                }
            },
        )
        .await?;
        Ok(SpawnedToolChild {
            tool,
            backend: ToolBackend::Owned,
        })
    }
}
