//! The families this crate serves, bundled for the composition root — and handed back down to the
//! session host through its [`DaemonRpcFamilies`] port.
//!
//! **Construction order is the contract.** Every handler clones the host's `Arc`s when it is built,
//! so [`RpcHandlers::install`] must run after the host's last `with_*`: a `with_*` applied later would
//! replace a value these handlers still hold. The host then keeps a clone of the bundle, which holds
//! handlers and never the host, so there is no `Arc` cycle to leak it.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tddy_rpc::{ServiceEntry, Status};
use tddy_service_interface::proto::accounts::ProviderRouteOption;
use tddy_session_lifecycle::connection_service::launch_ports::LaunchSessions;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::DaemonRpcFamilies;
use tddy_tool_engine::ExecToolServiceImpl;
use tddy_work_queue_api::api::rpc::WorkQueueHandler;

use crate::catalog_entry::build_catalog_entry;
use crate::catalog_service::CatalogServiceImpl;
use crate::project::{build_project_entry, ProjectServiceImpl};
use crate::work_queue::{build_pr_stack_entry, WorkQueueServiceImpl};
use crate::{CatalogRpcHandler, ExecToolRpcHandler, ProjectRpcHandler, WorkQueueRpcHandler};

/// What `DescribeSessionStartOptions` reads from a host's credential vaults (`#start-parity` 5/9):
/// the provider accounts that can run a harness, and the models of one account. Both are answered
/// from the caller's own vault, by the `session_token` the caller holds and no other.
///
/// Attached by [`RpcHandlers::attach_provider_accounts`] when the host has credential vaults —
/// implemented by the daemon over the very accounts service its RPC serves. A host
/// without them never attaches one, and the tool says so rather than offering no accounts silently.
#[async_trait]
pub trait ProviderAccountsPort: Send + Sync {
    /// The provider accounts `harness` can and cannot run on, as `ListProviderRoutes` answers them.
    async fn provider_routes(
        &self,
        session_token: &str,
        harness: &str,
    ) -> Result<Vec<ProviderRouteOption>, Status>;

    /// The model ids one provider account serves, as `ListProviderAccountModels` answers them.
    async fn provider_account_models(
        &self,
        session_token: &str,
        account_id: &str,
    ) -> Result<Vec<String>, Status>;
}

/// Every family served from this crate, each built from the same host.
///
/// `Clone` shares the handlers: a clone serves the very `Arc`s the original does.
#[derive(Clone)]
pub struct RpcHandlers {
    project: Arc<ProjectRpcHandler>,
    catalog: Arc<CatalogRpcHandler>,
    exec_tool: Arc<ExecToolRpcHandler>,
    work_queue: Arc<WorkQueueRpcHandler>,
    /// The launch snapshot the exec-tool handler late-binds to, set by
    /// [`DaemonRpcFamilies::attach_session_start`] when the host is given these families.
    session_launch: Arc<OnceLock<LaunchSessions>>,
    /// The provider accounts the exec-tool handler reads, set by
    /// [`RpcHandlers::attach_provider_accounts`].
    provider_accounts: Arc<OnceLock<Arc<dyn ProviderAccountsPort>>>,
}

impl RpcHandlers {
    /// Build every family's handler from `host`'s state.
    #[must_use]
    pub fn from_host(host: &DaemonSessionHost) -> Self {
        Self::build(host, Arc::new(ExecToolRpcHandler::from_host(host)))
    }

    /// The bundle over one exec-tool handler: every other family from `host`, and the
    /// handler's late-bound cells shared with the bundle.
    fn build(host: &DaemonSessionHost, exec_tool: Arc<ExecToolRpcHandler>) -> Self {
        let session_launch = exec_tool.session_launch_cell();
        let provider_accounts = exec_tool.provider_accounts_cell();
        let mut work_queue = WorkQueueRpcHandler::from_host(host);
        work_queue.work_queue_github = exec_tool.work_queue_github_cell();
        work_queue.work_queue_engine = exec_tool.work_queue_engine_cell();
        work_queue.holds_refresh = exec_tool.holds_refresh_cell();
        work_queue.operator_decisions = exec_tool.operator_decisions_cell();
        work_queue.queue_pr_syncs = exec_tool.queue_pr_syncs_cell();
        work_queue.forked_gh = exec_tool.forked_gh_cell();
        Self {
            project: Arc::new(ProjectRpcHandler::from_host(host)),
            catalog: Arc::new(CatalogRpcHandler::from_host(host)),
            exec_tool,
            work_queue: Arc::new(work_queue),
            session_launch,
            provider_accounts,
        }
    }

    /// Attach the provider accounts `DescribeSessionStartOptions` answers from. The composition root
    /// calls this once, on a host with credential vaults, with the accounts service that host serves.
    /// A second attach keeps the first.
    pub fn attach_provider_accounts(&self, port: Arc<dyn ProviderAccountsPort>) {
        if self.provider_accounts.set(port).is_err() {
            log::error!("the provider accounts were attached twice; keeping the first attachment");
        }
    }

    /// Reach GitHub through `clients` from the stack tools and the work-queue family
    /// (`#orchestrators` 7/11) — the daemon's own REST clients, or a suite's stand-in. Nothing is
    /// reached until this is called: what needs GitHub is refused. A second attach keeps the first.
    pub fn attach_stack_github(
        &self,
        clients: Arc<dyn crate::exec_tool::work_queue_tools::WorkQueueGithubClients>,
    ) {
        if self
            .exec_tool
            .work_queue_github_cell()
            .set(clients)
            .is_err()
        {
            log::error!("the stack tools' GitHub was attached twice; keeping the first attachment");
        }
    }

    /// Keep the state of each PR assigned to a work item on the item, through `syncs`
    /// (`#queue-truth` 7/12) — the daemon's PR sync, or a suite's stand-in. Nothing is synced until
    /// this is called. A second attach keeps the first.
    pub fn attach_queue_pr_syncs(
        &self,
        syncs: Arc<dyn tddy_work_queue_api::api::state_sync::QueuePrSyncs>,
    ) {
        if self.exec_tool.queue_pr_syncs_cell().set(syncs).is_err() {
            log::error!("the queue PR syncs were attached twice; keeping the first attachment");
        }
    }

    /// Run every stack operation of the stack tools, the work-queue family and the schedule
    /// watchers through `engine` — the daemon's work queue, or a suite's. Nothing runs until this
    /// is called: what runs a stack operation is refused. A second attach keeps the first.
    pub fn attach_work_queue_engine(
        &self,
        engine: Arc<dyn tddy_work_queue_api::api::engine::WorkQueueEngine>,
    ) {
        if !self.exec_tool.work_queue_engine_cell().attach(engine) {
            log::error!("the work queue engine was attached twice; keeping the first attachment");
        }
    }

    /// Start the group's session through `starts` instead of this host's start path
    /// (`#pr-groups` 5/5) — a suite's recording double. A second attach keeps the first.
    pub fn attach_group_session_start(
        &self,
        starts: Arc<dyn crate::exec_tool::GroupSessionStarts>,
    ) {
        if self
            .exec_tool
            .group_session_start_cell()
            .set(starts)
            .is_err()
        {
            log::error!("the group-session start was attached twice; keeping the first attachment");
        }
    }

    /// Measure the free space a new member worktree needs through `space` instead of this host's
    /// `df` (`#pr-groups` 5/5) — a suite's fixed reading. A second attach keeps the first.
    pub fn attach_worktree_free_space(&self, space: Arc<dyn crate::exec_tool::WorktreeFreeSpace>) {
        if self
            .exec_tool
            .worktree_free_space_cell()
            .set(space)
            .is_err()
        {
            log::error!("the worktree free space was attached twice; keeping the first attachment");
        }
    }

    /// The automations engine over the host's store (`#automations` 2/4), its ports this daemon's
    /// turn and message delivery; `None` on a host installed without automations. The daemon's
    /// runner ticks it; a test ticks it at a `now` of its own.
    pub fn automation_engine(
        &self,
    ) -> Option<Arc<dyn tddy_automations_api::api::host_automations::AutomationRuns>> {
        self.exec_tool.automation_engine()
    }

    /// Run this host's automations engine over `cues` (`#automations` 2/4). `None` when the host
    /// keeps no automations store — there is nothing to run.
    pub fn start_automation_runner(
        &self,
        cues: crate::exec_tool::automation_runner::AutomationCues,
    ) -> Option<tokio::task::JoinHandle<()>> {
        self.exec_tool.start_automation_runner(cues)
    }

    /// Start waking this host's idle watching orchestrators from `cues` (`#activity-wake` 3/3):
    /// the trigger they come from must already be registered on the host's bus.
    pub fn start_watch_waker(
        &self,
        cues: crate::exec_tool::watch_wake::WakeCues,
        timings: crate::exec_tool::watch_wake::WakeTimings,
    ) -> tokio::task::JoinHandle<()> {
        self.exec_tool.start_watch_waker(cues, timings)
    }

    /// Start relaying this host's sessions' notifications to the connected hosts they concern, and
    /// taking theirs (n5), keeping the relay's cursors under `state_dir`. `None` when the host keeps
    /// no notification log, or the relay's state cannot be read (logged).
    pub fn start_notification_relay(
        &self,
        state_dir: std::path::PathBuf,
        timings: crate::exec_tool::notification_relay::RelayTimings,
    ) -> Option<tokio::task::JoinHandle<()>> {
        self.exec_tool.start_notification_relay(state_dir, timings)
    }

    /// Re-attach the watchers of every work queue that still has armed schedules (`#workqueue`
    /// 14/14), so an arming survives a daemon restart. Runs once, at startup.
    pub fn start_armed_schedule_watchers(&self) -> tokio::task::JoinHandle<usize> {
        let work_queue = Arc::clone(&self.work_queue);
        tokio::spawn(async move { work_queue.reattach_armed_schedules().await })
    }

    /// Start the PR sync of every work queue that already has PRs assigned (`#queue-truth` 7/12),
    /// so an assignment survives a daemon restart. Runs once, at startup, after
    /// [`Self::attach_queue_pr_syncs`].
    pub fn start_queue_pr_syncs(&self) -> tokio::task::JoinHandle<usize> {
        let work_queue = Arc::clone(&self.work_queue);
        tokio::spawn(async move { work_queue.reattach_queue_pr_syncs().await })
    }

    /// Re-attach the stack followers of every work queue that still has a group stack registered
    /// (`#pr-groups` 4/5), so a registration survives a daemon restart. Runs once, at startup.
    pub fn start_stack_followers(&self) -> tokio::task::JoinHandle<usize> {
        let work_queue = Arc::clone(&self.work_queue);
        tokio::spawn(async move { work_queue.reattach_stack_followers().await })
    }

    /// Build the handlers from `host` and install them on it as its [`DaemonRpcFamilies`] — the
    /// composition root's last step before the host goes behind its `Arc`. Returns both, so the
    /// root serves the same handlers on its own transports.
    #[must_use]
    pub fn install(host: DaemonSessionHost) -> (DaemonSessionHost, Self) {
        let handlers = Self::from_host(&host);
        let host = host.with_rpc_families(Arc::new(handlers.clone()));
        (host, handlers)
    }

    /// Attach the host service the project-home tools answer host questions from — the
    /// composition root's wired service, with its operator files and Coder vaults. A second
    /// attach keeps the first.
    pub fn attach_host_service(
        &self,
        host_service: Arc<dyn tddy_host_service_api::api::caller_hosts::CallerHosts>,
    ) {
        self.exec_tool.attach_host_service(host_service);
    }

    /// Attach the `gh` a session's account access asks, run as this daemon forks it. A second
    /// attach keeps the first.
    pub fn attach_forked_gh(
        &self,
        gh: Arc<dyn tddy_host_service_api::api::github_cli::HostGithubCli>,
    ) {
        if self.exec_tool.forked_gh_cell().set(gh).is_err() {
            log::error!("the forked gh was attached twice; keeping the first attachment");
        }
    }

    /// This daemon's routes to the daemons that hold queues (`#queue-truth` 4/12).
    pub fn queue_host_routes(
        &self,
    ) -> Arc<dyn tddy_work_queue_api::api::state_sync::QueueHostRoutes> {
        self.exec_tool.queue_host_routes()
    }

    /// Evaluate a queue's readiness holds again through `refresh` after its limits are edited, by the
    /// tool or the RPC (`#queue-truth` 6/12). A second attach keeps the first.
    pub fn attach_holds_refresh(
        &self,
        refresh: Arc<dyn tddy_work_queue_api::api::state_sync::HoldsRefresh>,
    ) {
        if self.exec_tool.holds_refresh_cell().set(refresh).is_err() {
            log::error!("the holds refresh was attached twice; keeping the first attachment");
        }
    }

    /// Keep the questions to the operator — asked by the tool, answered by the RPC — through
    /// `decisions` (`#queue-truth` 9/12): the daemon's, or a suite's stand-in. A second attach keeps
    /// the first.
    pub fn attach_operator_decisions(
        &self,
        decisions: Arc<dyn tddy_work_queue_api::api::state_sync::QueueOperatorDecisions>,
    ) {
        if self
            .exec_tool
            .operator_decisions_cell()
            .set(decisions)
            .is_err()
        {
            log::error!("the operator decisions were attached twice; keeping the first attachment");
        }
    }

    /// Write a session's report to its own item through `reports` (`#queue-truth` 11/12): the
    /// daemon's, or a suite's stand-in. A second attach keeps the first.
    pub fn attach_session_reports(
        &self,
        reports: Arc<dyn tddy_work_queue_api::api::state_sync::QueueSessionReports>,
    ) {
        if self.exec_tool.session_reports_cell().set(reports).is_err() {
            log::error!("the session reports were attached twice; keeping the first attachment");
        }
    }

    /// Take the item state a peer sends for this daemon's queues through `applier`
    /// (`#queue-truth` 4/12). A second attach keeps the first.
    pub fn attach_remote_signals(
        &self,
        applier: Arc<dyn tddy_work_queue_api::api::state_sync::RemoteSignalsApplier>,
    ) {
        self.exec_tool.attach_remote_signals(applier);
    }

    /// Attach the orchestrator task tools the project-home task tools are served from — the
    /// composition root's tools over its shared task registry. A second attach keeps the first.
    pub fn attach_task_tools(&self, tools: Arc<crate::exec_tool::task_tools::DaemonTaskTools>) {
        self.exec_tool.attach_task_tools(tools);
    }

    /// Attach the orchestrator host tools the project-home host tools are served from — the
    /// composition root's roster and lifecycle resolver. A second attach keeps the first.
    pub fn attach_host_tools(&self, sources: Arc<crate::exec_tool::host_tools::HostToolSources>) {
        self.exec_tool.attach_host_tools(sources);
    }

    /// Attach the app debug tools (`#app-debug` n1) — the composition root's one instance, shared
    /// with the settings service and `AppDebugService`. A second attach keeps the first.
    pub fn attach_app_debug(&self, tools: Arc<dyn tddy_app_debug_api::api::tools::AppDebugTools>) {
        self.exec_tool.attach_app_debug(tools);
    }

    /// `project.ProjectService`, answered by the shared [`ProjectRpcHandler`].
    #[must_use]
    pub fn project_service(&self) -> ProjectServiceImpl<ProjectRpcHandler> {
        ProjectServiceImpl::new(Arc::clone(&self.project))
    }

    /// `catalog.CatalogService`, answered by the shared [`CatalogRpcHandler`].
    #[must_use]
    pub fn catalog_service(&self) -> CatalogServiceImpl<CatalogRpcHandler> {
        CatalogServiceImpl::new(Arc::clone(&self.catalog))
    }

    /// `exec_tools.ExecToolService`, answered by the shared [`ExecToolRpcHandler`].
    #[must_use]
    pub fn exec_tool_service(&self) -> ExecToolServiceImpl<ExecToolRpcHandler> {
        ExecToolServiceImpl::new(Arc::clone(&self.exec_tool))
    }

    /// `work_queue.WorkQueueService`, answered by the shared [`WorkQueueRpcHandler`].
    #[must_use]
    pub fn work_queue_service(&self) -> WorkQueueServiceImpl<WorkQueueRpcHandler> {
        WorkQueueServiceImpl::new(Arc::clone(&self.work_queue))
    }

    /// The transport entries of every family served from this crate.
    #[must_use]
    pub fn entries(&self) -> Vec<ServiceEntry> {
        vec![
            build_catalog_entry(self.catalog_service()),
            tddy_tool_engine::build_exec_tool_entry(self.exec_tool_service()),
            build_project_entry(self.project_service()),
            build_pr_stack_entry(self.work_queue_service()),
        ]
    }
}

impl DaemonRpcFamilies for RpcHandlers {
    fn work_queue_handler(&self) -> Arc<dyn WorkQueueHandler> {
        Arc::clone(&self.work_queue) as Arc<dyn WorkQueueHandler>
    }

    fn service_entries(&self) -> Vec<ServiceEntry> {
        self.entries()
    }

    /// The project-home session start and list read the host through this snapshot. A second
    /// attach keeps the first, which is the one the families were wired to.
    fn attach_session_start(&self, launch: LaunchSessions) {
        if self.session_launch.set(launch).is_err() {
            log::error!("the session launch was attached twice; keeping the first attachment");
        }
    }
}
