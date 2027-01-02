//! Shared test helpers for the families this crate serves, on top of
//! [`tddy_session_lifecycle::test_util`].
//!
//! Import with:
//! ```ignore
//! use tddy_daemon_rpc::test_util::{test_service, TestDaemon};
//! ```

use std::ops::Deref;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_host_service_api::api::caller_hosts::{
    CallerHosts, DerivedHostResolutionError, ResolvedDerivedHost,
};
use tddy_rpc::{Request, Response, Status};
use tddy_service_interface::proto::catalog::{
    CatalogService, ListAgentModelsRequest, ListAgentModelsResponse, ListAgentsRequest,
    ListAgentsResponse, ListSubagentsRequest, ListSubagentsResponse, ListToolsRequest,
    ListToolsResponse,
};
use tddy_service_interface::proto::exec_tools::{
    ApprovalRequest, ApprovalResponse, ConversationWorktreeRequest, ConversationWorktreeResponse,
    ExecToolService, ExecuteToolChunk, ExecuteToolRequest, ExecuteToolResponse,
    ListExecToolsRequest, ListExecToolsResponse, ListSessionToolCallsRequest,
    ListSessionToolCallsResponse,
};
use tddy_service_interface::proto::host::{
    ListDerivedHostsResponse, ListSshConfigHostsResponse, ProbeOutcome,
};
use tddy_service_interface::proto::project::{
    AddProjectToHostRequest, AddProjectToHostResponse, CreateProjectRequest, CreateProjectResponse,
    ListProjectBranchesRequest, ListProjectBranchesResponse, ListProjectsRequest,
    ListProjectsResponse, ProjectService, SetProjectAccountsRequest, SetProjectAccountsResponse,
    SetProjectDefaultBranchRequest, SetProjectDefaultBranchResponse,
    SetProjectOrchestratorDefaultsRequest, SetProjectOrchestratorDefaultsResponse,
};
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_worktree_service_api::api::stream::MpscResultStream;

use crate::RpcHandlers;

/// The caller's hosts a test daemon's project-home tools answer from when a suite attaches none of
/// its own: a daemon that reaches no host, for the callers its resolver knows. A suite that needs
/// fixture operator files or Coder accounts attaches the real host service to the handlers it
/// installs instead, and wraps them with [`TestDaemon::from_handlers`].
pub(crate) struct NoCallerHosts {
    user_resolver: tddy_daemon_kernel_api::api::SessionUserResolver,
}

impl NoCallerHosts {
    pub(crate) fn over(user_resolver: tddy_daemon_kernel_api::api::SessionUserResolver) -> Self {
        Self { user_resolver }
    }

    fn signed_in(&self, session_token: &str) -> Result<(), Status> {
        (self.user_resolver)(session_token)
            .map(|_| ())
            .ok_or_else(|| Status::unauthenticated("invalid or expired session"))
    }
}

#[async_trait]
impl CallerHosts for NoCallerHosts {
    async fn list_ssh_config_hosts(
        &self,
        session_token: &str,
    ) -> Result<ListSshConfigHostsResponse, Status> {
        self.signed_in(session_token)?;
        Ok(ListSshConfigHostsResponse {
            outcome: ProbeOutcome::Ok as i32,
            ..Default::default()
        })
    }

    async fn list_derived_hosts(
        &self,
        session_token: &str,
    ) -> Result<ListDerivedHostsResponse, Status> {
        self.signed_in(session_token)?;
        Ok(ListDerivedHostsResponse {
            outcome: ProbeOutcome::Ok as i32,
            ..Default::default()
        })
    }

    async fn resolve_derived_host(
        &self,
        session_token: &str,
        id: &str,
    ) -> Result<ResolvedDerivedHost, DerivedHostResolutionError> {
        self.signed_in(session_token)
            .map_err(|_| DerivedHostResolutionError::Unauthenticated)?;
        Err(DerivedHostResolutionError::Unknown {
            id: id.to_string(),
            listed: Vec::new(),
        })
    }
}

/// A lifecycle [`TestDaemon`](tddy_session_lifecycle::test_util::TestDaemon) with this crate's
/// [`RpcHandlers`] installed as its `DaemonRpcFamilies` — what `runtime::build` assembles — and
/// answering the families served here through those same handlers.
#[derive(Clone)]
pub struct TestDaemon {
    daemon: tddy_session_lifecycle::test_util::TestDaemon,
    handlers: RpcHandlers,
}

impl TestDaemon {
    /// Install the handlers on `host`, which must already carry every `with_*` the suite wants:
    /// the handlers share its state from here on (see [`RpcHandlers::install`]), and hosts that
    /// reach none are attached for them.
    #[must_use]
    pub fn from_host(host: DaemonSessionHost) -> Self {
        let caller_hosts = Arc::new(NoCallerHosts::over(host.user_resolver()));
        let (host, handlers) =
            RpcHandlers::install(host.with_session_tools(tddy_tool_engine::session_tools()));
        handlers.attach_host_service(caller_hosts);
        Self::from_handlers(
            tddy_session_lifecycle::test_util::TestDaemon::from_arc(Arc::new(host)),
            handlers,
        )
    }

    /// Wrap handlers a suite installed on its own host and wired itself — above all the host
    /// service it attached through [`RpcHandlers::attach_host_service`], its fixture service
    /// over an operator home. Nothing is attached here: the handlers arrive complete.
    #[must_use]
    pub fn from_handlers(
        daemon: tddy_session_lifecycle::test_util::TestDaemon,
        handlers: RpcHandlers,
    ) -> Self {
        Self { daemon, handlers }
    }

    /// Serve the families here for a lifecycle `daemon` whose host is already behind its `Arc` —
    /// one a suite built with [`RpcHandlers::install`] and also serves over LiveKit. The handlers
    /// answering here are built from the same host, so they share every `Arc` with the ones
    /// installed on it: the same task registry, jails, roster and idle tracker, not copies.
    #[must_use]
    pub fn serving(daemon: tddy_session_lifecycle::test_util::TestDaemon) -> Self {
        let handlers = RpcHandlers::from_host(daemon.connection());
        let host = daemon.connection();
        handlers.attach_host_service(Arc::new(NoCallerHosts::over(host.user_resolver())));
        Self { daemon, handlers }
    }

    /// The handlers this daemon serves, and installed on its host.
    #[must_use]
    pub fn handlers(&self) -> &RpcHandlers {
        &self.handlers
    }

    /// Same contract as the lifecycle `TestDaemon`'s. Safe after the handlers are installed: the
    /// roster cadence is the host's alone, and no handler holds it.
    #[must_use]
    pub fn with_roster_keepalive_interval(mut self, interval: std::time::Duration) -> Self {
        self.daemon = self.daemon.with_roster_keepalive_interval(interval);
        self
    }

    /// Same contract as the lifecycle `TestDaemon`'s. Safe after the handlers are installed: what
    /// builds a jail is the host's alone, and the exec-tool handler holds only the registry the
    /// jails it builds land in — the same one the host holds.
    #[must_use]
    pub fn with_workspace_sandbox_provisioner(
        mut self,
        provisioner: Arc<dyn tddy_daemon_sandbox_api::api::WorkspaceSandboxProvisioner>,
    ) -> Self {
        self.daemon = self.daemon.with_workspace_sandbox_provisioner(provisioner);
        self
    }
}

/// [`tddy_session_lifecycle::test_util::test_service`], with this crate's [`RpcHandlers`]
/// installed: the same host, resolvers and sandbox RPC bridge, answering the families served here
/// through the handlers `runtime::build` would build.
///
/// [`TEST_TOKEN`](tddy_session_lifecycle::test_util::TEST_TOKEN) resolves to
/// [`TEST_USER`](tddy_session_lifecycle::test_util::TEST_USER); any other token returns `None`.
#[must_use]
pub fn test_service(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: PathBuf,
    assembly: tddy_session_lifecycle_contract::HostAssembly,
) -> TestDaemon {
    let daemon = TestDaemon::from_host(tddy_session_lifecycle::test_util::test_host(
        fs,
        sessions_base,
        assembly,
    ));
    daemon.as_arc().install_sandbox_rpc_bridge();
    daemon
}

impl Deref for TestDaemon {
    type Target = tddy_session_lifecycle::test_util::TestDaemon;

    fn deref(&self) -> &Self::Target {
        &self.daemon
    }
}

#[async_trait]
impl ProjectService for TestDaemon {
    async fn list_projects(
        &self,
        request: Request<ListProjectsRequest>,
    ) -> Result<Response<ListProjectsResponse>, Status> {
        self.handlers.project_service().list_projects(request).await
    }

    async fn create_project(
        &self,
        request: Request<CreateProjectRequest>,
    ) -> Result<Response<CreateProjectResponse>, Status> {
        self.handlers
            .project_service()
            .create_project(request)
            .await
    }

    async fn add_project_to_host(
        &self,
        request: Request<AddProjectToHostRequest>,
    ) -> Result<Response<AddProjectToHostResponse>, Status> {
        self.handlers
            .project_service()
            .add_project_to_host(request)
            .await
    }

    async fn list_project_branches(
        &self,
        request: Request<ListProjectBranchesRequest>,
    ) -> Result<Response<ListProjectBranchesResponse>, Status> {
        self.handlers
            .project_service()
            .list_project_branches(request)
            .await
    }

    async fn set_project_default_branch(
        &self,
        request: Request<SetProjectDefaultBranchRequest>,
    ) -> Result<Response<SetProjectDefaultBranchResponse>, Status> {
        self.handlers
            .project_service()
            .set_project_default_branch(request)
            .await
    }

    async fn set_project_accounts(
        &self,
        request: Request<SetProjectAccountsRequest>,
    ) -> Result<Response<SetProjectAccountsResponse>, Status> {
        self.handlers
            .project_service()
            .set_project_accounts(request)
            .await
    }

    async fn set_project_orchestrator_defaults(
        &self,
        request: Request<SetProjectOrchestratorDefaultsRequest>,
    ) -> Result<Response<SetProjectOrchestratorDefaultsResponse>, Status> {
        self.handlers
            .project_service()
            .set_project_orchestrator_defaults(request)
            .await
    }

    async fn update_project(
        &self,
        request: Request<tddy_service_interface::proto::project::UpdateProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::UpdateProjectResponse>, Status>
    {
        self.handlers
            .project_service()
            .update_project(request)
            .await
    }

    async fn delete_project(
        &self,
        request: Request<tddy_service_interface::proto::project::DeleteProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::DeleteProjectResponse>, Status>
    {
        self.handlers
            .project_service()
            .delete_project(request)
            .await
    }

    async fn restore_project(
        &self,
        request: Request<tddy_service_interface::proto::project::RestoreProjectRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::RestoreProjectResponse>, Status>
    {
        self.handlers
            .project_service()
            .restore_project(request)
            .await
    }

    async fn list_pending_waits(
        &self,
        request: Request<tddy_service_interface::proto::project::ListPendingWaitsRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::ListPendingWaitsResponse>, Status>
    {
        self.handlers
            .project_service()
            .list_pending_waits(request)
            .await
    }

    async fn cancel_pending_wait(
        &self,
        request: Request<tddy_service_interface::proto::project::CancelPendingWaitRequest>,
    ) -> Result<Response<tddy_service_interface::proto::project::CancelPendingWaitResponse>, Status>
    {
        self.handlers
            .project_service()
            .cancel_pending_wait(request)
            .await
    }

    async fn list_project_automations(
        &self,
        request: Request<tddy_service_interface::proto::project::ListProjectAutomationsRequest>,
    ) -> Result<
        Response<tddy_service_interface::proto::project::ListProjectAutomationsResponse>,
        Status,
    > {
        self.handlers
            .project_service()
            .list_project_automations(request)
            .await
    }
}

#[async_trait]
impl CatalogService for TestDaemon {
    async fn list_tools(
        &self,
        request: Request<ListToolsRequest>,
    ) -> Result<Response<ListToolsResponse>, Status> {
        self.handlers.catalog_service().list_tools(request).await
    }

    async fn list_agents(
        &self,
        request: Request<ListAgentsRequest>,
    ) -> Result<Response<ListAgentsResponse>, Status> {
        self.handlers.catalog_service().list_agents(request).await
    }

    async fn list_agent_models(
        &self,
        request: Request<ListAgentModelsRequest>,
    ) -> Result<Response<ListAgentModelsResponse>, Status> {
        self.handlers
            .catalog_service()
            .list_agent_models(request)
            .await
    }

    async fn list_subagents(
        &self,
        request: Request<ListSubagentsRequest>,
    ) -> Result<Response<ListSubagentsResponse>, Status> {
        self.handlers
            .catalog_service()
            .list_subagents(request)
            .await
    }
}

#[async_trait]
impl ExecToolService for TestDaemon {
    type StreamExecuteToolStream = MpscResultStream<ExecuteToolChunk>;

    async fn execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<ExecuteToolResponse>, Status> {
        self.handlers
            .exec_tool_service()
            .execute_tool(request)
            .await
    }

    async fn stream_execute_tool(
        &self,
        request: Request<ExecuteToolRequest>,
    ) -> Result<Response<Self::StreamExecuteToolStream>, Status> {
        self.handlers
            .exec_tool_service()
            .stream_execute_tool(request)
            .await
    }

    async fn list_exec_tools(
        &self,
        request: Request<ListExecToolsRequest>,
    ) -> Result<Response<ListExecToolsResponse>, Status> {
        self.handlers
            .exec_tool_service()
            .list_exec_tools(request)
            .await
    }

    async fn list_session_tool_calls(
        &self,
        request: Request<ListSessionToolCallsRequest>,
    ) -> Result<Response<ListSessionToolCallsResponse>, Status> {
        self.handlers
            .exec_tool_service()
            .list_session_tool_calls(request)
            .await
    }

    async fn conversation_worktree(
        &self,
        request: Request<ConversationWorktreeRequest>,
    ) -> Result<Response<ConversationWorktreeResponse>, Status> {
        self.handlers
            .exec_tool_service()
            .conversation_worktree(request)
            .await
    }

    async fn request_approval(
        &self,
        request: Request<ApprovalRequest>,
    ) -> Result<Response<ApprovalResponse>, Status> {
        self.handlers
            .exec_tool_service()
            .request_approval(request)
            .await
    }
}

mod work_queue_service;
