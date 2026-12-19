use crate::work_queue_parent;

use crate::harness_from_spec::child_session_type;

use uuid::Uuid;

use tddy_session_split::attached_initial_prompt::attached_initial_prompt;

use tddy_session_files::attachment_progress::AttachmentProgressSink;

use tddy_rpc::Status;

use tddy_service::proto::session::StartSessionResponse;

use tddy_rpc::Response;

use std::path::PathBuf;
use std::sync::Arc;
use tddy_core::session_metadata::is_orchestrator_role;

use crate::svc_start_session_core::CliStart;

use crate::harness_from_spec::{
    resolve_session_agent_for_user, CliSessionAgent, CliSessionType,
};
use crate::launch_ports::LaunchSessions;
use crate::placement::managed_recipe_for;
use crate::session_provider_route::{session_route_sources_with_default, start_route, RouteAgent};
use crate::start_request_checks::{
    refuse_a_cli_start_without_a_model, refuse_a_target_combination,
    refuse_an_effort_the_agent_cannot_take, refuse_an_unsupported_cli_session_start,
};
use tddy_service::proto::session::StartSessionRequest;
use tddy_session_split::split_start::resolve_caller_chosen_session_id;

impl LaunchSessions {
    /// The refusals the start path would answer an unsandboxed, co-located claude-cli `req` with
    /// before it creates anything — a missing model, a caller-chosen id, an unknown recipe, and a
    /// provider route the owner's vault cannot serve — checked by the same functions, starting and
    /// creating nothing. For a caller that must stop something before the start may begin
    /// (replacing a project's main), so a refusal leaves it unstopped. A spawn that fails after
    /// these pass is not caught here.
    pub(crate) fn refuse_a_claude_cli_start_up_front(
        &self,
        req: &StartSessionRequest,
    ) -> Result<(), Status> {
        refuse_a_cli_start_without_a_model(req, Some(&*self.coding_agents))?;
        refuse_an_effort_the_agent_cannot_take(req, Some(&*self.coding_agents))?;
        resolve_caller_chosen_session_id(&req.requested_session_id, req.session_type.trim())?;
        managed_recipe_for(req)?;
        // The agent the session type names — `claude` for `claude-cli`, a dropped-in copy for its own.
        let session_type = req.session_type.trim();
        let agent_id = self
            .coding_agents
            .agents()
            .for_session_type(session_type)
            .map(|spec| spec.id.clone())
            .ok_or_else(|| {
                Status::failed_precondition(format!("no coding agent spec launches {session_type}"))
            })?;
        let access = self.host.session_account_access(&req.session_token);
        let sources = session_route_sources_with_default(req, session_type, &access)?;
        start_route(
            &access,
            RouteAgent::OnHost {
                agents: Some(&*self.coding_agents),
                id: &agent_id,
            },
            &sources,
            req.model.trim(),
        )?;
        Ok(())
    }

    /// Where a new CLI-agent session lives, the id it is given, and its first prompt.
    pub(super) async fn cli_start_prelude(
        &self,
        req: &StartSessionRequest,
        progress: &AttachmentProgressSink,
        os_user: &str,
    ) -> Result<CliStart, Status> {
        let sessions_base = tddy_daemon_kernel::user_paths::sessions_base_for_user(
            os_user,
            Some(&self.tddy_data_dir),
        )
        .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let session_id = Uuid::now_v7().to_string();
        crate::start_request_checks::record_requested_github_source(
            &*self.fs,
            req,
            &tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, &session_id),
        )?;
        let initial_prompt = attached_initial_prompt(
            &self.attachment_state(),
            req,
            os_user,
            &sessions_base,
            &session_id,
            progress,
        )
        .await?;
        Ok(CliStart {
            sessions_base,
            session_id,
            initial_prompt,
        })
    }
}

impl LaunchSessions {
    /// The start of a CLI coding agent that is cut a worktree of its own (`opencode-cli`, `muse-cli`,
    /// `warp-cli`), launched from its spec: refused over a managed codebase or, when sandboxed, on a
    /// placement its spec excludes; its agent settled where it runs before anything is cut —
    /// resolved on this host, or for a start on a target read from its spec and asked of the target
    /// ([`Self::agent_to_launch`]); then the shared CLI prelude, and the agent in its jail when
    /// the session is sandboxed or in a PTY when it is not.
    pub(super) async fn start_cli_harness(
        &self,
        kind: CliSessionType,
        req: &StartSessionRequest,
        progress: &AttachmentProgressSink,
        os_user: &str,
    ) -> Result<Response<StartSessionResponse>, Status> {
        // The work item's files ride every start that names the item — resolved before anything is
        // created, so a refused fetch leaves no worktree behind.
        let req = &self.start_request_with_work_item_files(req).await?;
        refuse_a_target_combination(req)?;
        // Settled first, with nothing of the start created: the managed-codebase refusal reads the
        // agent's spec, and a target without the agent fails the start before any worktree is cut.
        let target_shell = self.start_target_shell(req)?;
        // The daemon host dials the plain-ssh target itself before anything asks the target for
        // something (`#key-unlock` 6/7): its connection key is settled as the session's OS user
        // first — `agent_to_launch`'s probe is the first dial of the target.
        let target = crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
            .map_err(|e| Status::invalid_argument(e.to_string()))?;
        if let Some(target) = &target {
            let operator = (self.user_resolver)(&req.session_token).unwrap_or_default();
            let operator = (!operator.is_empty()).then_some(operator.as_str());
            let asker = self
                .askpass
                .as_deref()
                .map(|endpoint| endpoint as &dyn tddy_ssh_key::OperatorPassphrase);
            let prompting =
                crate::target_start_agent::start_connection_key_prompting(req, operator, asker);
            self.settle_the_target_connection_key(
                Some(target),
                os_user,
                prompting,
                &self.the_daemon_host_key_loading(),
            )
            .await?;
        }
        let session_agent = self
            .agent_to_launch(
                kind.clone(),
                &target_shell,
                crate::start_request_checks::effective_run_in_tmux(req),
                os_user,
            )
            .await?;
        // A session on a target first asks whether the key its git uses there works without this
        // machine (`#target-key` 1/3) — before anything of the start exists. A start from the form
        // (`#target-key` 3/3) asks the operator for the key's passphrase and loads it into the
        // target's agent; a start by an agent tool asks the orchestrating session's owner through
        // the inbox instead.
        if let Some(shell) = &target_shell {
            if let Some(git_url) = crate::target_start_agent::the_git_url_of_a_target_start(
                &self.tddy_data_dir,
                req,
                os_user,
                shell.as_ref(),
            )
            .await
            {
                let operator = (self.user_resolver)(&req.session_token).unwrap_or_default();
                let operator = (!operator.is_empty()).then_some(operator.as_str());
                let asker = self
                    .askpass
                    .as_deref()
                    .map(|endpoint| endpoint as &dyn tddy_ssh_key::OperatorPassphrase);
                let prompting =
                    crate::target_start_agent::start_key_prompting(req, operator, asker);
                tddy_ssh_key::settle_git_key(
                    shell.as_ref(),
                    &git_url,
                    prompting,
                    &self.the_target_key_loading(),
                )
                .await
                .map(|_| ())
                .map_err(|refusal| refusal.status())?;
            }
        }
        refuse_an_unsupported_cli_session_start(&session_agent.agent.spec, kind.name, req)?;
        if req.sandbox {
            self.require_sandbox_placement(kind.name)?;
        }
        let start = self.cli_start_prelude(req, progress, os_user).await?;
        let session_id = start.session_id.clone();
        let started = if req.sandbox {
            self.start_sandboxed_cli_harness_from_request(
                &session_agent,
                req,
                os_user,
                start,
                progress,
            )
            .await?
        } else {
            self.start_cli_harness_from_request(&session_agent, req, os_user, start, progress)
                .await?
        };
        // A started orchestrator watches its project's trunk (`#orchestra` 5/9).
        if is_orchestrator_role(req.session_role.trim()) {
            self.host.orchestrator_running(
                os_user,
                req.project_id.trim(),
                &session_id,
                &req.session_token,
            );
        }
        Ok(started)
    }

    /// The seeded roster, resolved before the spawn, then the agent's route and its start.
    async fn start_cli_harness_from_request(
        &self,
        session_agent: &CliSessionAgent,
        req: &StartSessionRequest,
        os_user: &str,
        start: CliStart,
        progress: &AttachmentProgressSink,
    ) -> Result<Response<StartSessionResponse>, Status> {
        let mut started_agents = self
            .agent_roster
            .seeded_roster_records_placed(&req.specialized_agents, &req.clone_placed_agents)
            .await?;
        let clones = tddy_session_agents::agent_host_callbacks::DaemonSeedCloneClaimant {
            service: self.agent_roster.clone(),
        };
        let agent_tool_socket = self.agent_tool_socket_of(os_user).await?;
        let account_access = self.host.session_account_access(&req.session_token);
        let route_sources =
            session_route_sources_with_default(req, session_agent.kind.name, &account_access)?;
        let managed = self.managed_wiring_of(req, os_user, &start)?;
        let role = self.start_role(
            req.session_role.trim(),
            &start.session_id,
            &start.sessions_base,
            &req.session_token,
            &agent_tool_socket,
        )?;
        // The session's own shell gets the session tool transport: minted under the caller, so its
        // `tddy-tools monitor` / `send` resolve this daemon and authenticate as the session
        // (`#activity-wake` 4/5, 5/5).
        let session_tool_token = self.session_tool_token_for(&start.session_id, &req.session_token);
        let orchestrator = self.orchestrator_link_of(req);
        let reports_to = self.reports_to_of(orchestrator.as_ref(), &start.sessions_base);
        crate::opencode_cli_spawn::start_cli_harness_session(
            crate::opencode_cli_spawn::session_start::CliSessionStart {
                fs: std::sync::Arc::clone(&self.fs),
                kind: session_agent.kind.clone(),
                agent: &session_agent.agent,
                config: &self.config,
                tddy_data_dir: &self.tddy_data_dir,
                agent_tool_socket: &agent_tool_socket,
                cli_manager: &self.cli_manager,
                os_user,
                session_id: &start.session_id,
                session_token: &req.session_token,
                sessions_base: start.sessions_base,
                model: req.model.trim(),
                project_id: req.project_id.trim(),
                repo_path: req.repo_path.trim(),
                branch_worktree_intent: req.branch_worktree_intent.trim(),
                new_branch_name: req.new_branch_name.trim(),
                selected_integration_base_ref: req.selected_integration_base_ref.trim(),
                selected_branch_to_work_on: req.selected_branch_to_work_on.trim(),
                work_queue_parent: self.spawn_work_queue_parent_of(req),
                orchestrator: orchestrator.clone(),
                reports_to,
                initial_prompt: &start.initial_prompt,
                agents: &mut started_agents,
                semantic_index: req.semantic_index,
                create_remote_branch: req.create_remote_branch,
                task_registry: &self.task_registry,
                agent_clones: &clones,
                account_access: &account_access,
                route_sources: &route_sources,
                progress,
                run_in_tmux: crate::start_request_checks::effective_run_in_tmux(req),
                permission_mode: req.permission_mode.trim(),
                dangerously_skip_permissions: req.dangerously_skip_permissions,
                effort: req.effort.trim(),
                ssh_config_host: req.ssh_config_host.trim(),
                target: crate::remote_agent_launch::session_target_of_proto(req.target.as_ref())
                    .map_err(|e| Status::invalid_argument(e.to_string()))?,
                subject: (self.user_resolver)(&req.session_token).unwrap_or_default(),
                coder_credentials: Arc::clone(&self.coder_credentials),
                hook_delivery: self.hook_report_delivery.clone(),
                hook_followers: self.remote_hook_followers.clone(),
                legacy_connect: req.legacy_connect,
                managed_codebase: req.managed_codebase,
                managed,
                role,
                session_tool_token,
                renewal_site: self.token_renewal_site(),
            },
        )
        .await
    }

    fn managed_wiring_of(
        &self,
        req: &StartSessionRequest,
        os_user: &str,
        start: &CliStart,
    ) -> Result<Option<crate::cli_agent_steps::ManagedWiring>, Status> {
        // A managed codebase driven by a recipe: admitted only for a spec declaring
        // `managed_workflow` (`refuse_an_unsupported_cli_session_start`). An unknown recipe is a
        // request error, never silently ignored.
        let managed_recipe = managed_recipe_for(req)?;
        let conversation_spawn_handler = self.managed_spawn_handler(
            &managed_recipe,
            os_user,
            &start.session_id,
            req.project_id.trim(),
            &start.sessions_base,
            &req.session_token,
        );
        let managed = managed_recipe.map(|recipe| crate::cli_agent_steps::ManagedWiring {
            recipe,
            conversation_spawn_handler,
        });
        Ok(managed)
    }
}

/// What a conversation or pr-stack child is started from. The request that spawns one names no
/// agent: it runs its parent session's own ([`child_session_type`]).
pub(crate) struct SpawnedChild<'a> {
    pub os_user: &'a str,
    pub session_id: &'a str,
    pub sessions_base: PathBuf,
    pub model: &'a str,
    pub project_id: &'a str,
    pub new_branch_name: &'a str,
    pub selected_integration_base_ref: &'a str,
    pub initial_prompt: &'a str,
    /// The orchestrator the child descends from.
    pub work_queue_parent: work_queue_parent::SpawnWorkQueueParent<'a>,
    /// The orchestrator's recorded session type, whose agent the child runs.
    pub parent_session_type: Option<&'a str>,
    /// The owner's vault the child resolves its project's account over.
    pub account_access: &'a crate::session_acting_identity::SessionAccountAccess,
}

impl LaunchSessions {
    /// Start a conversation or pr-stack child through the one CLI launch, as its parent's agent: a
    /// host without coding agents, a parent that records no session type and a parent that is no
    /// CLI agent's refuse it `FAILED_PRECONDITION` before anything is cut.
    pub(crate) async fn start_spawned_cli_child(
        &self,
        child: SpawnedChild<'_>,
    ) -> Result<Response<StartSessionResponse>, Status> {
        let kind = child_session_type(Some(&*self.coding_agents), child.parent_session_type)?;
        let session_agent =
            resolve_session_agent_for_user(&self.coding_agents, kind, child.os_user).await?;
        let mut started_agents = Vec::new();
        let clones = tddy_session_agents::agent_host_callbacks::DaemonSeedCloneClaimant {
            service: self.agent_roster.clone(),
        };
        let agent_tool_socket = self.agent_tool_socket_of(child.os_user).await?;
        // A child runs on its vendor: the orchestrator's account is not inherited.
        let route_sources = tddy_core::provider_route::RouteSources::default();
        crate::opencode_cli_spawn::start_cli_harness_session(
            crate::opencode_cli_spawn::session_start::CliSessionStart {
                fs: std::sync::Arc::clone(&self.fs),
                kind: session_agent.kind.clone(),
                agent: &session_agent.agent,
                config: &self.config,
                tddy_data_dir: &self.tddy_data_dir,
                agent_tool_socket: &agent_tool_socket,
                cli_manager: &self.cli_manager,
                os_user: child.os_user,
                session_id: child.session_id,
                // The orchestrator is a session of this daemon: nothing leaves the host, so no
                // peer is asked with a token.
                session_token: "",
                sessions_base: child.sessions_base,
                model: child.model,
                project_id: child.project_id,
                // A child cuts its own worktree.
                repo_path: "",
                branch_worktree_intent: "new_branch_from_base",
                new_branch_name: child.new_branch_name,
                selected_integration_base_ref: child.selected_integration_base_ref,
                selected_branch_to_work_on: "",
                work_queue_parent: child.work_queue_parent,
                orchestrator: None,
                reports_to: None,
                initial_prompt: child.initial_prompt,
                agents: &mut started_agents,
                // A spawned child never runs its own semantic index, nor pushes a remote branch.
                semantic_index: false,
                create_remote_branch: false,
                task_registry: &self.task_registry,
                agent_clones: &clones,
                account_access: child.account_access,
                route_sources: &route_sources,
                // Nobody watches a spawned child's start: the orchestrator is told its id.
                progress: &AttachmentProgressSink::discarding(),
                // A spawned child's agent is the PTY child itself, never run in tmux.
                run_in_tmux: false,
                permission_mode: "",
                dangerously_skip_permissions: false,
                effort: "",
                ssh_config_host: "",
                target: None,
                subject: child.account_access.subject().unwrap_or_default(),
                coder_credentials: Arc::clone(&self.coder_credentials),
                hook_delivery: self.hook_report_delivery.clone(),
                hook_followers: self.remote_hook_followers.clone(),
                // A spawned child is never a managed-codebase session, and has no standing role.
                managed_codebase: false,
                managed: None,
                role: crate::project_home_launch::StartRole::ordinary(),
                // The child's start carries no caller token — there is nothing to mint an agent
                // credential under — so its shell runs without the session tool transport, as
                // before.
                session_tool_token: None,
                renewal_site: self.token_renewal_site(),
                // A spawned child is co-located and names no target, so the many-call
                // selector has nothing to select.
                legacy_connect: false,
            },
        )
        .await
    }
}

impl LaunchSessions {
    /// The stack parent `req` names, resolved through this daemon; none when it names none.
    fn spawn_work_queue_parent_of<'a>(
        &'a self,
        req: &'a StartSessionRequest,
    ) -> work_queue_parent::SpawnWorkQueueParent<'a> {
        match Some(req.work_queue_parent.trim()).filter(|s| !s.is_empty()) {
            Some(session_id) => work_queue_parent::SpawnWorkQueueParent::OwnedBy {
                session_id,
                daemon_instance_id: req.work_queue_parent_daemon_instance_id.trim(),
                work_item_id: req.work_item_id.trim(),
                session_token: &req.session_token,
                host: self,
            },
            None => work_queue_parent::SpawnWorkQueueParent::NoParent,
        }
    }
}
