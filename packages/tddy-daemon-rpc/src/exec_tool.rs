//! Family L — `exec_tools.ExecToolService`.

mod agent_token_renewal;
mod app_debug;
mod app_debug_eval;
mod app_debug_inspect;
pub mod automation_runner;
mod base_freshness;
mod home_caller_confirmation;
pub mod home_terminal_leases;
pub mod host_tools;
mod lsp_root_store;
mod lsp_roots;
pub mod notification_relay;
mod orchestrator_reach;
mod path_access;
mod path_guard;
mod ports;
mod project_home;
mod project_home_inbox;
mod project_home_remote;
mod project_home_session_follow;
mod project_home_start_options;
mod project_home_watch_stream;
mod project_home_watches;
pub mod queue_sync;
mod result_frames;
mod role_guard;
mod session_files;
mod session_messages;
pub mod task_tools;
mod vault_pre_gate;
mod watch_events;
pub mod watch_wake;
pub(crate) mod work_item_git_tools;
pub mod work_queue_tools;

/// The group-session legs' ports (`#pr-groups` 5/5), re-exported for the suites that attach doubles
/// through [`crate::families::RpcHandlers::attach_group_session_start`] and
/// [`crate::families::RpcHandlers::attach_worktree_free_space`].
pub use work_item_git_tools::group_legs::{GroupSessionStarts, WorktreeFreeSpace};

pub use result_frames::EXEC_TOOL_FRAME_BYTES;

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use tddy_coding_subagent_api::api::ApprovalRouting;
use tddy_credentials_api::api::CredentialVaults;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_host_service::HostServiceImpl;
use tddy_host_service_api::api::github_cli::HostGithubCli;
use tddy_rpc::Status;
use tddy_session_activity_api::api::project_notifications::ProjectNotifications;
use tddy_session_files_api::api::host_documents::HostDocuments;
use tddy_session_files_api::api::session_files::SessionFileStores;
use tddy_session_lifecycle::connection_service::launch_ports::LaunchSessions;
use tddy_session_lifecycle::connection_service::{DaemonSessionHost, LocalExecTools};
use tddy_session_lifecycle::peer_routing::PeerRouting;
use tddy_session_lifecycle::relay_idle::RpcActivity;
use tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore;
use tddy_terminal_rpc_api::api::TerminalControl;
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_work_queue_api::api::state_sync::QueuePrSyncs;
use tddy_worktree_service_api::api::host_worktrees::ProjectWorktreeSizes;

use crate::families::ProviderAccountsPort;
use crate::{CatalogRpcHandler, ProjectRpcHandler};

/// The exec-tool RPCs: the caller's identity, the peer a split session's tools are forwarded
/// to, and the three places a tool actually runs — this host's task registry, a workspace sandbox,
/// or a hosted agent clone.
pub struct ExecToolRpcHandler {
    config: DaemonConfig,
    user_resolver: SessionUserResolver,
    tddy_data_dir: PathBuf,
    /// Where a user's sessions, projects and repositories live, as the host resolves it.
    user_dirs: Arc<dyn UserDirs>,
    /// The filesystem port every session-directory, changeset and project-registry read of the
    /// exec tools runs through, shared with the host.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The git the exec tools run, resolved at each use, shared with the host.
    git: tddy_git_exec_contract::GitResolver,
    /// The host's git operations; `None` refuses, by name, the work that needs them.
    host_git: crate::HostGitSlot,
    /// Where this host stages pre-session uploads — a work item file tool's host-document
    /// resolution reads the staged arm from it.
    staging_base_dir: PathBuf,
    /// This host's documents, which a work item file tool resolves its source through.
    host_documents: Arc<dyn HostDocuments>,
    /// The session files the session-file tools write and list.
    session_file_stores: Arc<dyn SessionFileStores>,
    peer_routing: PeerRouting,
    rpc_activity: RpcActivity,
    local_exec_tools: LocalExecTools,
    /// The exec tool ports the host was given, which the project-home, reach, LSP root and typing
    /// calls run through; `None` on a host wired with none, which refuses them.
    session_tools: Option<SessionTools>,
    /// The host's full session start and list paths, late-bound when the RPC families are attached
    /// to the host (`#project-home` 5/7). Unset on a handler built from a host that was never given
    /// its families, and a project-home tool that needs it then refuses.
    session_launch: Arc<OnceLock<LaunchSessions>>,
    /// What a running session settles its owner's locked vault with before a work-item git tool
    /// or a work-queue tool reads it (`#vault-prompt` 5/5). `None` on a host with none installed,
    /// whose tools read the vault as it stands, as before.
    session_vault_settle: Option<tddy_agent_launch::session_vault_settle::SessionVaultSettle>,
    /// The routes a headless conversation's permission approval is answered through. `None` on a
    /// host with none wired, which refuses every approval.
    approval_routes: Option<Arc<dyn ApprovalRouting>>,
    /// What the project-home tools read from the host beyond the session store.
    project_home_host: ProjectHomeHost,
    /// This host's automations engine over its store, with this daemon's delivery ports
    /// (`#automations` 2/4). `None` on a host with no store installed, whose automation tools
    /// refuse and whose runner never starts.
    automation_engine: Option<Arc<dyn tddy_automations_api::api::host_automations::AutomationRuns>>,
    /// Finds the language-server executor an added LSP root is warmed with.
    lsp_executor: tddy_toolcall_api::api::lsp::LspExecutorLookup,
}

/// The host resources only the project-home tools use, held together so the handler stays within
/// its field budget.
pub(crate) struct ProjectHomeHost {
    /// What an armed schedule's watcher signs its own short-lived tokens with (`#workqueue` 14/14).
    pub(crate) session_token_signer: Option<tddy_github_session_token::SessionTokenSigner>,
    /// Names a session, as `RenameSession` does.
    pub(crate) session_names: Arc<dyn tddy_changeset_api::api::session_names::SessionNames>,
    /// The git work on session worktrees a restore runs.
    pub(crate) session_worktrees:
        Arc<dyn tddy_session_worktree_api::api::session_worktree_git::SessionWorktreeGit>,
    /// What asks GitHub who a token belongs to, for a git tool's commit identity; `None` on a host
    /// that was given none.
    pub(crate) account_identity_probe: Option<
        tddy_session_lifecycle::connection_service::session_acting_identity::AccountIdentityProbe,
    >,
    /// The tokens this daemon signs and verifies with: a relay call to a peer is minted with them,
    /// and a peer's relay call verified (n5). `None` on a daemon that signs nothing, which neither
    /// relays nor takes relayed records.
    pub(crate) session_tokens: Option<tddy_daemon_auth_session_tokens::SessionTokens>,
    /// The GitHub inbox and the project credentials it reads with — `work_queue_status` reads PRs
    /// through it (`#workqueue` 6/14).
    pub(crate) pull_requests:
        Arc<dyn tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests>,
    /// The PR sync of the queues this daemon holds — an assigned PR's state is kept on its item —
    /// set by [`RpcHandlers::attach_queue_pr_syncs`](crate::RpcHandlers::attach_queue_pr_syncs);
    /// empty on a daemon with no GitHub inbox.
    pub(crate) queue_pr_syncs: Arc<OnceLock<Arc<dyn QueuePrSyncs>>>,
    /// The vaults a project-home git tool reads a target's GitHub identity from (`#project-home` 7/7).
    pub(crate) credential_vaults: Option<Arc<dyn CredentialVaults>>,
    pub(crate) github_cli: Arc<dyn HostGithubCli>,
    /// The size calculator the Worktrees screen streams from, shared with the host, so a project-home
    /// `ListWorktrees` call reads the same calculation state (`#start-parity` 3/9).
    pub(crate) worktree_sizes: Option<Arc<dyn ProjectWorktreeSizes>>,
    /// The host's worktree operations, for the stack tools; `None` refuses the work needing them.
    pub(crate) worktrees:
        Option<Arc<dyn tddy_worktree_service_api::api::host_worktrees::HostWorktrees>>,
    /// What runs a push from a stack tool; `None` refuses it by name.
    pub(crate) git_ops:
        Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>>,
    /// The catalogue, project and host RPCs `DescribeSessionStartOptions` answers its lists from,
    /// called in-process on this host (`#start-parity` 5/9).
    pub(crate) catalog: Arc<CatalogRpcHandler>,
    pub(crate) projects: Arc<ProjectRpcHandler>,
    /// The host service the project-home tools answer host questions from, late-bound by
    /// [`ExecToolRpcHandler::attach_host_service`]; unset until attached, and a project-home
    /// tool that needs it then refuses (see [`ExecToolRpcHandler::host_service`]).
    pub(crate) host_service: Arc<OnceLock<Arc<HostServiceImpl>>>,
    /// The provider accounts this host's vaults hold, late-bound by
    /// [`RpcHandlers::attach_provider_accounts`](crate::RpcHandlers::attach_provider_accounts).
    pub(crate) provider_accounts: Arc<OnceLock<Arc<dyn ProviderAccountsPort>>>,
    /// The terminals `ReadSessionTerminal` reads a session's main terminal through: the store the
    /// terminal RPCs resolve through, sandbox first (`#home-inbox` 2/8).
    pub(crate) terminals: DaemonTerminalSessionStore,
    /// The control lease of every terminal this host serves, the one `ClaimSessionTerminal` takes and
    /// `SendSessionKeys` verifies (`#home-inbox` 5/8).
    pub(crate) terminal_control: Arc<dyn TerminalControl>,
    /// The control tokens this host's project-home sessions hold on its terminals, kept here so the
    /// agent never sees one (`#home-inbox` 5/8).
    pub(crate) leases: Arc<home_terminal_leases::HomeTerminalLeases>,
    /// The permission prompts this host's claude-cli hooks hold open, the registry
    /// `AnswerSessionPermission` delivers into (`#home-inbox` 6/8).
    pub(crate) answers: Arc<dyn tddy_session_activity_api::api::session_answers::SessionAnswers>,
    /// The access requests `RequestPathAccess` records and the activity service lists and answers
    /// (`#orchestra` 6/9).
    pub(crate) path_access: Arc<dyn tddy_session_activity_api::api::path_access::PathAccess>,
    /// The project notification log the daemon registered on its bus, which
    /// `WaitProjectNotifications` and `ReadProjectNotifications` read (`#home-inbox` 7/8). `None`
    /// on a host with none installed.
    pub(crate) notification_log: Option<Arc<dyn ProjectNotifications>>,
    /// The bus a session's `PostSessionMessage` is published on (`#activity-wake` 5/5). `None` on a
    /// host with none.
    pub(crate) notification_bus: Option<crate::work_queue::activity::SessionPublisher>,
    /// Names a session the way every other surface does, without the host's coding agents.
    pub(crate) labels: Arc<dyn tddy_session_activity_api::api::session_labels::SessionLabels>,
    /// This host's session records, which list the sessions of a sessions directory.
    pub(crate) records: Arc<dyn tddy_session_activity_api::api::session_records::SessionRecords>,
    /// The task tools (`#host-roster` 5/10), late-bound by [`ExecToolRpcHandler::attach_task_tools`];
    /// unset until attached, and a task tool then refuses.
    pub(crate) task_tools: Arc<OnceLock<Arc<task_tools::DaemonTaskTools>>>,
    /// The host tools (`#host-roster` 9/10), late-bound by
    /// [`ExecToolRpcHandler::attach_host_tools`]; unset until attached, and a host tool then
    /// refuses (see [`ExecToolRpcHandler::host_tools`]).
    pub(crate) host_tools: Arc<OnceLock<Arc<host_tools::HostToolSources>>>,
    /// The app debug tools (`#app-debug` n1), late-bound by
    /// [`ExecToolRpcHandler::attach_app_debug`]; unset until attached, and then no session is
    /// offered them and every call refuses.
    pub(crate) app_debug: Arc<OnceLock<Arc<dyn tddy_app_debug_api::api::tools::AppDebugTools>>>,
    /// The session watches the watch tools keep and every orchestrator's answer carries the events
    /// of (`#activity-wake` 2/3). `None` on a host with none.
    pub(crate) session_watches:
        Option<Arc<dyn tddy_session_activity_api::api::session_inbox::SessionFollowing>>,
    /// This host's activity surface, which `NotifyOperator` publishes through in process
    /// (`#home-inbox` 11/11).
    pub(crate) activity: Arc<tddy_session_lifecycle::connection_service::PeerRoutedActivity>,
    /// This host's automations store, which the four automation tools keep and the engine runs
    /// (`#automations` 2/4). `None` on a host with none installed.
    pub(crate) automations:
        Option<Arc<dyn tddy_automations_api::api::host_automations::HostAutomations>>,
    /// This host's recorded metrics, which the two metrics tools read (`#bounds` 12/13).
    pub(crate) metrics_store: Option<Arc<dyn tddy_metrics_store_api::api::MetricHistory>>,
    /// Settles the work-queue fetch's SSH key before git runs (`#key-unlock` 5/7); `None` fetches
    /// as before.
    pub(crate) git_key_gate:
        Option<Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>>,
    /// How the stack tools reach GitHub (`#orchestrators` 7/11), late-bound by
    /// [`RpcHandlers::attach_stack_github`](crate::RpcHandlers::attach_stack_github); a call that
    /// needs GitHub is refused when nothing is attached.
    pub(crate) work_queue_github: Arc<OnceLock<Arc<dyn work_queue_tools::WorkQueueGithubClients>>>,
    /// What evaluates a queue's readiness holds again after its limits are edited (`#queue-truth`
    /// 6/12), late-bound by [`RpcHandlers::attach_holds_refresh`](crate::RpcHandlers::attach_holds_refresh);
    /// an edit refreshes nothing until it is attached.
    pub(crate) holds_refresh:
        Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::HoldsRefresh>>>,
    /// What asks, withdraws and answers a queue's questions to the operator (`#queue-truth` 9/12),
    /// late-bound by [`RpcHandlers::attach_operator_decisions`](crate::RpcHandlers::attach_operator_decisions);
    /// those tools and the answer are refused until it is attached.
    pub(crate) operator_decisions:
        Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::QueueOperatorDecisions>>>,
    /// What writes a session's report to its own item (`#queue-truth` 11/12), late-bound by
    /// [`RpcHandlers::attach_session_reports`](crate::RpcHandlers::attach_session_reports); that
    /// tool is refused until it is attached.
    pub(crate) session_reports:
        Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::QueueSessionReports>>>,
    /// What runs a stack's operations, late-bound by
    /// [`RpcHandlers::attach_work_queue_engine`](crate::RpcHandlers::attach_work_queue_engine); a
    /// call that runs one is refused when nothing is attached.
    pub(crate) work_queue_engine: work_queue_tools::AttachedEngine,
    /// How the group session spawn starts the session (`#pr-groups` 5/5), late-bound by
    /// [`RpcHandlers::attach_group_session_start`](crate::families::RpcHandlers::attach_group_session_start);
    /// this host's start path when nothing is attached.
    pub(crate) group_session_start:
        Arc<OnceLock<Arc<dyn work_item_git_tools::group_legs::GroupSessionStarts>>>,
    /// How the member-worktree leg reads the free space where the worktrees live, late-bound by
    /// [`RpcHandlers::attach_worktree_free_space`](crate::families::RpcHandlers::attach_worktree_free_space);
    /// this host's `df` when nothing is attached.
    pub(crate) worktree_free_space:
        Arc<OnceLock<Arc<dyn work_item_git_tools::group_legs::WorktreeFreeSpace>>>,
    /// This host's notification relay, set by
    /// [`ExecToolRpcHandler::start_notification_relay`]: what a peer's follow registers with (n5).
    /// Shared with the host, whose activity service reads its follow interests to decide what a
    /// session's `activity` events are recorded for.
    pub(crate) relay: Arc<
        OnceLock<Arc<dyn tddy_session_activity_api::api::notification_relay::NotificationRelaying>>,
    >,
    /// Where a batch relayed here cues the waker, set by
    /// [`ExecToolRpcHandler::start_watch_waker`]: a relayed record never rides this host's bus.
    pub(crate) relayed_cues: OnceLock<tokio::sync::mpsc::Sender<watch_wake::WakeCue>>,
    /// What applies the item state a peer sends for this host's queues (`#queue-truth` 4/12), set
    /// by [`ExecToolRpcHandler::attach_remote_signals`]; a call is refused until it is.
    pub(crate) queue_sync:
        OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::RemoteSignalsApplier>>,
}

impl ExecToolRpcHandler {
    /// A handler sharing `host`'s state — the same task registry, sandboxes and hosted clones, so
    /// a tool it runs is one the rest of the daemon can see.
    #[must_use]
    pub fn from_host(host: &DaemonSessionHost) -> Self {
        let session_launch: Arc<OnceLock<LaunchSessions>> = Arc::new(OnceLock::new());
        Self {
            config: host.config().clone(),
            user_resolver: host.user_resolver(),
            tddy_data_dir: host.tddy_data_dir().to_path_buf(),
            user_dirs: host.user_dirs(),
            fs: host.fs(),
            git: host.git(),
            host_git: host.host_git(),
            staging_base_dir: host.staging_base_dir(),
            host_documents: host.host_documents(),
            session_file_stores: host.session_file_stores(),
            peer_routing: host.peer_routing(),
            rpc_activity: host.rpc_activity(),
            local_exec_tools: host.local_exec_tools(),
            session_tools: host.session_tools(),
            session_launch: Arc::clone(&session_launch),
            approval_routes: host.approval_routes(),
            lsp_executor: host.lsp_executor_lookup(),
            session_vault_settle: host.session_vault_settle(),
            project_home_host: ProjectHomeHost {
                account_identity_probe: host.account_identity_probe(),
                session_names: host.session_names(),
                session_worktrees: host.session_worktree_git(),
                credential_vaults: host.credential_vaults(),
                github_cli: host.github_cli(),
                worktree_sizes: host.worktree_size_calculator(),
                worktrees: host.installed_worktrees(),
                git_ops: host.session_git_op_runner(),
                catalog: Arc::new(CatalogRpcHandler::from_host(host)),
                projects: Arc::new(ProjectRpcHandler::from_host(host)),
                host_service: Arc::new(OnceLock::new()),
                provider_accounts: Arc::new(OnceLock::new()),
                terminals: host.terminal_sessions(),
                terminal_control: host.terminal_control(),
                leases: Arc::new(home_terminal_leases::HomeTerminalLeases::following(
                    host.agent_ends(),
                )),
                answers: host.session_answers(),
                path_access: host.path_access(),
                notification_log: host.project_notification_log(),
                notification_bus: host.notification_publisher(),
                labels: host.labels_without_agents(),
                records: host.session_records(),
                session_watches: host.session_watches(),
                activity: Arc::new(host.activity_service()),
                automations: host.automations(),
                metrics_store: host.metrics_store(),
                git_key_gate: host.git_key_gate(),
                work_queue_github: Arc::new(OnceLock::new()),
                holds_refresh: Arc::new(OnceLock::new()),
                operator_decisions: Arc::new(OnceLock::new()),
                session_reports: Arc::new(OnceLock::new()),
                work_queue_engine: work_queue_tools::AttachedEngine::default(),
                group_session_start: Arc::new(OnceLock::new()),
                worktree_free_space: Arc::new(OnceLock::new()),
                pull_requests: Arc::new(host.clone()),
                queue_pr_syncs: Arc::new(OnceLock::new()),
                session_token_signer: host.session_token_signer(),
                session_tokens: host.session_tokens(),
                relay: host.notification_relay_handle(),
                relayed_cues: OnceLock::new(),
                queue_sync: OnceLock::new(),
                task_tools: Arc::new(OnceLock::new()),
                host_tools: Arc::new(OnceLock::new()),
                app_debug: Arc::new(OnceLock::new()),
            },
            automation_engine: host.automations().map(|automations| {
                automations.engine(Arc::new(automation_runner::AutomationDelivery::from_host(
                    host,
                    Arc::clone(&session_launch),
                )))
            }),
        }
    }

    /// The host's exec tool ports, or the refusal of `what` on a host given none.
    pub(crate) fn session_tools_to(&self, what: &str) -> Result<&SessionTools, Status> {
        self.session_tools.as_ref().ok_or_else(|| {
            Status::failed_precondition(format!(
                "this host has no exec tools installed, so it cannot {what}"
            ))
        })
    }

    /// What an orchestrator's write is judged by: this host's grants and reach.
    pub(crate) fn write_grants(&self) -> role_guard::WriteGrants<'_> {
        role_guard::WriteGrants {
            access: self.project_home_host.path_access.as_ref(),
            reaches: self
                .session_tools
                .as_ref()
                .map(|tools| tools.reaches.as_ref()),
        }
    }

    /// Serve the task tools through `tools` (`#host-roster` 5/10). A second attach is ignored.
    pub fn attach_task_tools(&self, tools: Arc<task_tools::DaemonTaskTools>) {
        let _ = self.project_home_host.task_tools.set(tools);
    }

    /// Serve the host tools through `sources` (`#host-roster` 9/10): the composition root's
    /// roster and lifecycle resolver. A second attach is ignored.
    pub fn attach_host_tools(&self, sources: Arc<host_tools::HostToolSources>) {
        let _ = self.project_home_host.host_tools.set(sources);
    }

    /// Serve the app debug tools through `tools` (`#app-debug` n1): the offered-catalog widening
    /// and the app debug arm read them, and `AppDebugService` shares the same instance. A second
    /// attach is ignored.
    pub fn attach_app_debug(&self, tools: Arc<dyn tddy_app_debug_api::api::tools::AppDebugTools>) {
        let _ = self.project_home_host.app_debug.set(tools);
    }

    /// Answer approvals through `routes` (builder). Without it every approval is refused.
    #[must_use]
    pub fn with_approval_routes(mut self, routes: Arc<dyn ApprovalRouting>) -> Self {
        self.approval_routes = Some(routes);
        self
    }

    /// Attach the host service the project-home tools answer host questions from — the
    /// composition root's wired service, with its operator files and Coder vaults, so a start
    /// names and resolves the derived hosts the daemon itself lists for the caller. Called
    /// once, before the handler answers; a second attach keeps the first.
    pub fn attach_host_service(&self, host_service: Arc<HostServiceImpl>) {
        if self
            .project_home_host
            .host_service
            .set(host_service)
            .is_err()
        {
            log::error!("the host service was attached twice; keeping the first attachment");
        }
    }

    /// The host service the project-home tools answer host questions from: the one the
    /// composition root attached. When none was attached the tool is refused, naming the
    /// missing wiring — there is no bare service to fall back to, because one built here
    /// would read this host's SSH config with no Coder accounts and answer a different
    /// listing than the daemon itself serves.
    pub(crate) fn host_service(&self) -> Result<Arc<HostServiceImpl>, Status> {
        self.project_home_host
            .host_service
            .get()
            .cloned()
            .ok_or_else(|| {
                Status::failed_precondition(
                    "this daemon's host service was never attached to its exec-tool handler, \
                 so the host's derived hosts cannot be listed or resolved",
                )
            })
    }

    /// The host tools' sources the composition root attached — its hosts roster and lifecycle
    /// resolver. When none was attached the tool is refused, naming the missing wiring: a host
    /// tool answered from nothing would report every host off the roster rather than the
    /// caller's own.
    pub(crate) fn host_tools(&self) -> Result<Arc<host_tools::HostToolSources>, Status> {
        self.project_home_host
            .host_tools
            .get()
            .cloned()
            .ok_or_else(|| {
                Status::failed_precondition(
                    "this daemon's hosts roster was never attached to its exec-tool handler, \
                 so its hosts cannot be listed, added, removed, started or rescheduled",
                )
            })
    }

    /// The late-bound launch cell, shared with the families that attach it.
    pub(crate) fn session_launch_cell(&self) -> Arc<OnceLock<LaunchSessions>> {
        Arc::clone(&self.session_launch)
    }

    /// The late-bound holds-refresh cell, shared with the families that attach it.
    pub(crate) fn holds_refresh_cell(
        &self,
    ) -> Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::HoldsRefresh>>> {
        Arc::clone(&self.project_home_host.holds_refresh)
    }

    /// The late-bound operator-decisions cell, shared with the families that attach it.
    pub(crate) fn operator_decisions_cell(
        &self,
    ) -> Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::QueueOperatorDecisions>>> {
        Arc::clone(&self.project_home_host.operator_decisions)
    }

    /// The late-bound session-reports cell, shared with the families that attach it.
    pub(crate) fn session_reports_cell(
        &self,
    ) -> Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::QueueSessionReports>>> {
        Arc::clone(&self.project_home_host.session_reports)
    }

    /// The late-bound stack-tools GitHub cell, shared with the families that attach it.
    pub(crate) fn work_queue_github_cell(
        &self,
    ) -> Arc<OnceLock<Arc<dyn work_queue_tools::WorkQueueGithubClients>>> {
        Arc::clone(&self.project_home_host.work_queue_github)
    }

    /// The late-bound queue PR sync cell, shared with the families that attach it.
    pub(crate) fn queue_pr_syncs_cell(&self) -> Arc<OnceLock<Arc<dyn QueuePrSyncs>>> {
        Arc::clone(&self.project_home_host.queue_pr_syncs)
    }

    /// The late-bound work queue engine cell, shared with the families that attach it.
    pub(crate) fn work_queue_engine_cell(&self) -> work_queue_tools::AttachedEngine {
        self.project_home_host.work_queue_engine.clone()
    }

    /// The late-bound group-session start cell, shared with the families that attach it
    /// (`#pr-groups` 5/5).
    pub(crate) fn group_session_start_cell(
        &self,
    ) -> Arc<OnceLock<Arc<dyn work_item_git_tools::group_legs::GroupSessionStarts>>> {
        Arc::clone(&self.project_home_host.group_session_start)
    }

    /// The late-bound worktree free-space cell, shared with the families that attach it
    /// (`#pr-groups` 5/5).
    pub(crate) fn worktree_free_space_cell(
        &self,
    ) -> Arc<OnceLock<Arc<dyn work_item_git_tools::group_legs::WorktreeFreeSpace>>> {
        Arc::clone(&self.project_home_host.worktree_free_space)
    }

    /// The late-bound provider-account cell, shared with the families that attach it.
    pub(crate) fn provider_accounts_cell(&self) -> Arc<OnceLock<Arc<dyn ProviderAccountsPort>>> {
        Arc::clone(&self.project_home_host.provider_accounts)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn an_unattached_handler_refuses_rather_than_answering_from_a_bare_host_service() {
        // Given a handler no composition root attached a host service to
        let sessions = tempfile::tempdir().expect("sessions storage");
        let host = tddy_session_lifecycle::test_util::test_host(
            tddy_fs_testing::disk_fs(),
            sessions.path().to_path_buf(),
            tddy_session_lifecycle_testing::a_host_assembly(),
        );
        let handler = ExecToolRpcHandler::from_host(&host);

        // When a project-home tool asks it for the host service
        let refused = handler.host_service();

        // Then it refuses, naming the missing wiring, instead of building a bare service
        // whose listing (SSH config only, no Coder accounts) would silently differ
        match refused {
            Ok(_) => panic!("an unattached handler must refuse, not fall back"),
            Err(status) => assert!(
                status.message().contains("never attached"),
                "the refusal names the missing wiring: {}",
                status.message()
            ),
        }

        // And once the wired service is attached, that service is the one answered from
        handler.attach_host_service(Arc::new(HostServiceImpl::new(
            host.config().clone(),
            host.tddy_data_dir(),
            host.user_resolver(),
            tddy_fs_testing::disk_fs(),
        )));
        assert!(handler.host_service().is_ok());
    }
}
