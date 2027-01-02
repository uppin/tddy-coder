//! The project-home session's exec tools, answered on this daemon (`#project-home` 5/7).
//!
//! The four tools in [`tddy_tool_engine::project_home_tools`] are served here rather than by the
//! local tool runner: this is where the caller's role is read, where the host's own session list and
//! session start are reached through [`ProjectHomePort`], and where the call is recorded. Every other
//! exec tool still goes to [`LocalExecTools::run_exec_tool_locally`](tddy_session_lifecycle::connection_service::LocalExecTools::run_exec_tool_locally)
//! unchanged.
//!
//! The host's list and start are late-bound: the launch snapshot they run on is attached when the
//! RPC families are installed on the host (see `DaemonRpcFamilies::attach_session_start`), so a
//! project-home start is the same start any other caller gets, for every session type.
//!
//! A call naming a target on another host, a listing of every host, and a caller held on another
//! host are `project_home_remote`'s (`#start-parity` 1/9).
//!
//! A start is begun as a `StreamStartSession` and answered with its handle at once; its record is
//! the start ledger in the orchestrator's own session directory, read by `GetSessionStart` and
//! stopped by `CancelSessionStart` (`#start-parity` 4/9). The ledger is recovered the first time this
//! daemon process loads a home session's ledger, before any start is begun in it:
//! [`DaemonProjectHome::start_ledger_of`].
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

mod answer;
mod automations;
pub(in crate::exec_tool) mod caller;
pub(super) mod daemon_home;
mod lifecycle;
mod listing;
mod metrics;
mod notify;
mod port;
mod terminal;
pub(in crate::exec_tool) mod turn;

use std::path::Path;
use std::sync::Arc;

use tddy_agent_launch::conversation_spawn::session_tool_role;
use tddy_changeset_format::session_lifecycle::{
    unified_session_dir_path, validate_session_id_segment,
};
use tddy_coding_agent_specs_api::api::{CodingAgents, NoCodingAgents};
use tddy_daemon_kernel_api::api::daemon_identity::{
    local_base_instance_id_for_config, local_instance_id_for_config,
};
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::connection_service::launch_ports::LaunchSessions;
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_session_lifecycle::connection_service::start_choices;
use tddy_tool_engine::automation_tools::is_automation_tool;
use tddy_tool_engine::lsp_root_tools::is_lsp_root_tool;
use tddy_tool_engine::project_home_git_tools::is_project_home_git_tool;
use tddy_tool_engine::project_home_tools::{is_project_home_tool, session_offered_catalog_for};
use tddy_tool_engine_contract::ToolDef;
use tddy_tool_engine_session_tools::app_debug_tools::{app_debug_tool_defs, is_app_debug_tool};
use tddy_tool_engine_session_tools::base_freshness_tools::is_base_freshness_tool;
use tddy_tool_engine_session_tools::path_access_tools::is_path_access_tool;
use tddy_tool_engine_session_tools::session_file_tools::is_session_file_tool;
use tddy_tool_engine_session_tools::session_message_tools::is_session_message_tool;
use tddy_tool_engine_session_tools::work_item_git_tools::is_stack_git_tool;
use tddy_tool_engine_session_tools::work_queue_tools::caller_records::with_work_and_group_session_tools_offered_to;
use tddy_tool_engine_session_tools::work_queue_tools::is_stack_tool;

use super::project_home_remote::PeerSessionLists;
use super::ExecToolRpcHandler;
use crate::exec_tool::project_home::caller::project_home_caller;
use crate::exec_tool::project_home::caller::record_call;
use crate::exec_tool::project_home::caller::refuse_a_spawner_outside_its_own_sessions;
use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

impl ExecToolRpcHandler {
    /// Refuse a project-home tool whose caller's project is soft-deleted on this host.
    fn refuse_a_deleted_project(
        &self,
        session_token: &str,
        project_id: &str,
    ) -> Result<(), Status> {
        let os_user = self.os_user_of(session_token)?;
        let projects_dir = self
            .user_dirs
            .projects_path_for_user(&os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve projects path"))?;
        tddy_projects::project_storage::refuse_if_project_deleted(
            self.fs.as_ref(),
            &projects_dir,
            project_id,
        )
    }

    /// Run `req`'s tool on this host. The one place the exec-tool handlers reach the local runner,
    /// so the project-home tools are answered here, ahead of it, and every other tool is not.
    pub(super) async fn run_locally(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        // The app debug tools are served through the daemon's own gate (`#app-debug` n1); the
        // unary dispatch has already refused a call addressed at a peer, so this arm answers the
        // calls addressed here.
        if is_app_debug_tool(&req.tool_name) {
            return self.run_app_debug_tool(req).await;
        }
        if is_stack_git_tool(&req.tool_name) {
            return self.run_stack_git_tool(req, sessions_base).await;
        }
        if let Some(answered) = self.run_group_session_tool(req, sessions_base).await? {
            return Ok(answered);
        }
        if is_stack_tool(&req.tool_name) {
            return self.run_stack_tool(req, sessions_base).await;
        }
        if is_path_access_tool(&req.tool_name) {
            return self
                .run_path_access_tool(req, sessions_base, worktree_root)
                .await;
        }
        if is_lsp_root_tool(&req.tool_name) {
            return self
                .run_lsp_root_tool(req, sessions_base, worktree_root)
                .await;
        }
        if let Some(answered) = self
            .run_orchestrator_lsp(req, sessions_base, worktree_root)
            .await?
        {
            return Ok(answered);
        }
        if is_base_freshness_tool(&req.tool_name) {
            return self.run_base_freshness_tool(req, sessions_base).await;
        }
        if is_session_message_tool(&req.tool_name) {
            return self.run_session_message_tool(req, sessions_base).await;
        }
        if let Some(answered) = self
            .run_in_orchestrator_reach(req, sessions_base, worktree_root)
            .await?
        {
            return Ok(answered);
        }
        if let Some(answered) = self.run_granted_write(req, sessions_base).await? {
            return Ok(answered);
        }
        if is_session_file_tool(&req.tool_name) {
            return self.run_session_file_tool(req, sessions_base).await;
        }
        if self.is_inbox_watch_call(req, sessions_base) {
            return self.run_inbox_watch_tool(req, sessions_base).await;
        }
        if is_automation_tool(&req.tool_name) {
            return self.run_automation_tool(req, sessions_base).await;
        }
        if tddy_tool_engine_session_tools::task_tools::is_task_tool(&req.tool_name) {
            return self.run_task_tool(req, sessions_base).await;
        }
        if tddy_tool_engine_session_tools::host_tools::is_host_tool(&req.tool_name) {
            return self.run_host_tool(req, sessions_base).await;
        }
        if !is_project_home_tool(&req.tool_name) && !is_project_home_git_tool(&req.tool_name) {
            let os_user = self.os_user_of(&req.session_token)?;
            return Ok(self
                .local_exec_tools
                .run_exec_tool_locally(req, sessions_base, worktree_root, &os_user)
                .await);
        }
        let (home, role) =
            project_home_caller(&self.fs, sessions_base, &req.session_id, &req.tool_name)?;
        refuse_a_spawner_outside_its_own_sessions(&self.fs, sessions_base, &home, role, req)?;
        self.refuse_a_deleted_project(&req.session_token, &home.project_id)?;
        let response = match self.served_on_target_host(req).await? {
            Some(answered) => answered,
            None => {
                let peers = PeerSessionLists {
                    routing: self.peer_routing.clone(),
                    local_id: local_instance_id_for_config(&self.config),
                    request: req.clone(),
                };
                let os_user = self.os_user_of(&req.session_token)?;
                let local_id = local_instance_id_for_config(&self.config);
                self.project_home_port(req, os_user, sessions_base, Some(peers), local_id)?
                    .execute(&home, req)
                    .await
            }
        };
        record_call(&self.fs, sessions_base, req, &response);
        Ok(response)
    }

    /// [`ProjectHomePort`] over this host for `req`'s caller, whose sessions are `os_user`'s in
    /// `sessions_base`. `peers` lists the other hosts' sessions; `None` lists this host's alone.
    /// `caller_daemon_instance_id` is the daemon that owns the calling session: this host for a
    /// caller held here, the peer that confirmed it otherwise.
    pub(super) fn project_home_port(
        &self,
        req: &ExecuteToolRequest,
        os_user: String,
        sessions_base: &Path,
        peers: Option<PeerSessionLists>,
        caller_daemon_instance_id: String,
    ) -> Result<DaemonProjectHome, Status> {
        let github_user = self
            .config
            .users
            .mapping_for_os_user(&os_user)
            .map(|mapping| mapping.github_user);
        Ok(DaemonProjectHome {
            fs: std::sync::Arc::clone(&self.fs),
            launch: self.attached_launch(&req.tool_name)?,
            session_token: req.session_token.clone(),
            os_user,
            sessions_base: sessions_base.to_path_buf(),
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: Arc::clone(&self.user_dirs),
            identity: SessionAccountAccess::new(
                &self.fs,
                self.project_home_host.credential_vaults.clone(),
                self.user_resolver.clone(),
                &req.session_token,
            )
            .with_github_cli(self.project_home_host.github_cli.clone())
            .with_host_user_probe(self.project_home_host.account_identity_probe.clone()),
            daemon_instance_id: local_instance_id_for_config(&self.config),
            durable_instance_id: local_base_instance_id_for_config(&self.config),
            github_cli: self.project_home_host.github_cli.clone(),
            github_user,
            relay_credentials: self.relay_credentials(),
            peers,
            worktree_sizes: self.project_home_host.worktree_sizes.clone(),
            catalog: Arc::clone(&self.project_home_host.catalog),
            projects: Arc::clone(&self.project_home_host.projects),
            host_service: self.host_service()?,
            provider_accounts: self
                .project_home_host
                .provider_accounts
                .get()
                .map(Arc::clone),
            terminals: self.project_home_host.terminals.clone(),
            home_session_id: req.session_id.clone(),
            caller_daemon_instance_id,
            terminal_control: Arc::clone(&self.project_home_host.terminal_control),
            leases: Arc::clone(&self.project_home_host.leases),
            answers: Arc::clone(&self.project_home_host.answers),
            records: Arc::clone(&self.project_home_host.records),
            names: Arc::clone(&self.project_home_host.session_names),
            session_worktrees: Arc::clone(&self.project_home_host.session_worktrees),
            notification_log: self.project_home_host.notification_log.clone(),
            session_watches: self.project_home_host.session_watches.clone(),
            activity: Arc::clone(&self.project_home_host.activity),
            automations: self.project_home_host.automations.clone(),
            metrics_store: self.project_home_host.metrics_store.clone(),
        })
    }

    /// The host's launch snapshot, or a refusal naming the missing wiring when the families were
    /// never attached to a host.
    fn attached_launch(&self, tool_name: &str) -> Result<LaunchSessions, Status> {
        self.session_launch.get().cloned().ok_or_else(|| {
            Status::failed_precondition(format!(
                "tool {tool_name} is refused: this daemon's RPC families were never attached to its \
                 session host, so the host's session list and start are unreachable"
            ))
        })
    }

    /// The exec tools a `ListExecTools` caller is answered, once `session_token` is verified to map
    /// to an OS user: the set `session_id`'s agent is offered, or the daemon-wide catalog when the
    /// caller names no session.
    pub(super) async fn offered_catalog(
        &self,
        session_token: &str,
        session_id: &str,
    ) -> Result<Vec<ToolDef>, Status> {
        let os_user = self.os_user_of(session_token)?;
        if session_id.trim().is_empty() {
            return Ok(tddy_tool_engine::tool_catalog());
        }
        let mut catalogue = self.session_tool_catalog(&os_user, session_id)?;
        // The app debug tools join the offered set past the daemon's own gate, beside the work
        // and group-session widening the session's catalog was built with — and only when the
        // composition root attached the tools at all (`#app-debug` n1).
        if let Some(tools) = self.project_home_host.app_debug.get() {
            if tools.offers(session_token, session_id).await {
                catalogue.extend(app_debug_tool_defs());
            }
        }
        Ok(catalogue)
    }

    /// The exec tools `session_id`'s agent is offered. The role is read from the session's own record:
    /// a project-home session is offered the project-home catalog, its `StartSession` offering this
    /// daemon's eligible hosts and recipes, and any other session the daemon-wide catalog without the
    /// project-home tools.
    fn session_tool_catalog(
        &self,
        os_user: &str,
        session_id: &str,
    ) -> Result<Vec<ToolDef>, Status> {
        validate_session_id_segment(session_id)
            .map_err(|e| Status::invalid_argument(e.message()))?;
        let sessions_base = self
            .user_dirs
            .sessions_base_for_user(os_user, Some(&self.tddy_data_dir))
            .ok_or_else(|| Status::internal("could not resolve sessions path"))?;
        let session_dir = unified_session_dir_path(&sessions_base, session_id);
        let metadata = tddy_changeset_api::api::session_metadata::read_session_metadata_on(self.fs.as_ref(), &session_dir).map_err(|e| {
            Status::not_found(format!(
                "session {session_id}: cannot read its record to tell which tools it is offered ({e})"
            ))
        })?;
        let catalogue = session_offered_catalog_for(
            session_tool_role(&metadata),
            &start_choices(
                &self.peer_routing,
                // A handler whose launch sessions were never attached offers no agent.
                self.session_launch
                    .get()
                    .map(|launch| launch.coding_agents.agents() as &dyn CodingAgents)
                    .unwrap_or(&NoCodingAgents),
            ),
        );
        with_work_and_group_session_tools_offered_to(
            &self.fs,
            &|fs, dir| {
                tddy_changeset_api::api::session_metadata::read_session_metadata_on(fs, dir)
                    .map_err(|e| e.to_string())
            },
            catalogue,
            &sessions_base,
            session_id,
        )
        .map_err(|e| Status::permission_denied(format!("the work tools are refused: {e}")))
    }

    /// The OS user `session_token` maps to, as the start path resolves it.
    pub(super) fn os_user_of(&self, session_token: &str) -> Result<String, Status> {
        let github_user = (self.user_resolver)(session_token)
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
        self.config
            .os_user_for_github(&github_user)
            .ok_or_else(|| Status::permission_denied("user not mapped to OS user"))
    }
}

pub(super) fn status_error(status: Status) -> anyhow::Error {
    anyhow::anyhow!(status.message().to_string())
}
