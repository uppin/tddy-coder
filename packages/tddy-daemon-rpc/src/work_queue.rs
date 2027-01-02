//! Family P — `work_queue.WorkQueueService`.

pub mod activity;
mod base_sync_cache;
#[cfg(test)]
mod base_sync_cache_unit_tests;
mod blocking_lane;
#[cfg(test)]
mod blocking_lane_unit_tests;
mod branch_legs;
mod branch_reads;
#[cfg(test)]
mod branch_reads_unit_tests;
pub(crate) mod chain_health;
mod guards;
mod item_files;
mod item_writes;
pub(crate) mod move_activity;
mod ports;
mod pr_status;
mod project_stacks;
mod pull_base_rpc;
mod repoint_rpc;
mod service;
pub(crate) mod session_file_source;
mod warn_gate;
#[cfg(test)]
mod warn_gate_unit_tests;

pub use guards::validate_repoint_target;
/// `#fs-port` seam: [`referencing_sessions_by_stack`](project_stacks::referencing_sessions_by_stack) through the port, for `MemFs` tests.
pub use project_stacks::referencing_sessions_by_stack_on;
pub use service::{build_pr_stack_entry, WorkQueueServiceImpl};

use std::path::PathBuf;
use std::sync::{Arc, OnceLock};

use prost::Message;
use tddy_credentials_api::api::CredentialVaults;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_api::api::UserDirs;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_session_activity_api::api::session_records::SessionRecords;
use tddy_session_files_api::api::host_documents::HostDocuments;
use tddy_session_lifecycle::connection_service::{wire_same, DaemonSessionHost};
use tddy_session_lifecycle::peer_routing::PeerRouting;
use tddy_session_lifecycle::relay_idle::RpcActivity;
use tddy_session_worktree_api::api::session_worktree_git::SessionWorktreeGit;
use tddy_work_queue_api::api::state_sync::QueuePrSyncs;

/// The ten PR-stack RPCs: the caller's identity, the sessions and stack plans under
/// `tddy_data_dir`, the vaults the GitHub token a PR status is read with is sealed in, and the peer an orchestrator one
/// host over is reached through.
pub struct WorkQueueRpcHandler {
    config: DaemonConfig,
    user_resolver: SessionUserResolver,
    tddy_data_dir: PathBuf,
    /// Where a user's sessions, projects and repositories live, as the host resolves it.
    user_dirs: Arc<dyn UserDirs>,
    /// The filesystem port every session-directory, worktree and project-registry read of the
    /// PR-stack RPCs runs through, shared with the host.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The git the PR-stack RPCs run, resolved at each use, shared with the host.
    git: tddy_git_exec_contract::GitResolver,
    /// The host's git operations; `None` refuses, by name, the work that needs them.
    host_git: crate::HostGitSlot,
    /// The git work on the host's session worktrees: the base comparison and the chain base.
    session_worktrees: Arc<dyn SessionWorktreeGit>,
    /// The host's session records: who owns a branch, and the queue a session's row carries.
    session_records: Arc<dyn SessionRecords>,
    credential_vaults: Option<Arc<dyn CredentialVaults>>,
    /// The `gh` a Local gh orchestrator's repoint reads its token from.
    github_cli: Arc<dyn tddy_host_service_api::api::github_cli::HostGithubCli>,
    /// The `gh` a session's account access asks, shared with the exec-tool handler
    /// [`RpcHandlers::attach_forked_gh`](crate::RpcHandlers::attach_forked_gh) fills.
    pub(crate) forked_gh: crate::forked_gh::ForkedGhSlot,
    rpc_activity: RpcActivity,
    peer_routing: PeerRouting,
    /// The terminals and jails this daemon holds, which say which sessions are live.
    terminals: tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore,
    /// The host's GitHub inbox and the project credentials it reads a repository with
    /// (`#workqueue` 6/14): PR status, the status stream and an assigned PR are read through it.
    pull_requests:
        Arc<dyn tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests>,
    /// The PR sync of the queues this host holds — a PR assigned to a work item has its state kept
    /// on the item; shared with the exec-tool handler
    /// [`RpcHandlers::attach_queue_pr_syncs`](crate::RpcHandlers::attach_queue_pr_syncs) fills;
    /// empty on a host with no GitHub inbox.
    pub(crate) queue_pr_syncs: Arc<OnceLock<Arc<dyn QueuePrSyncs>>>,
    /// What an armed schedule's watcher signs its own short-lived tokens with (`#workqueue` 14/14);
    /// `None` on a daemon that signs nothing.
    session_token_signer: Option<tddy_github_session_token::SessionTokenSigner>,
    /// How this family reaches GitHub, shared with the exec-tool handler
    /// [`RpcHandlers::attach_stack_github`](crate::RpcHandlers::attach_stack_github) fills; empty on
    /// a host with nothing attached, where whatever needs GitHub is refused.
    pub(crate) work_queue_github:
        Arc<OnceLock<Arc<dyn crate::exec_tool::work_queue_tools::WorkQueueGithubClients>>>,
    /// What evaluates a queue's readiness holds again after its limits are edited, shared with the
    /// exec-tool handler [`RpcHandlers::attach_holds_refresh`](crate::RpcHandlers::attach_holds_refresh) fills.
    pub(crate) holds_refresh:
        Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::HoldsRefresh>>>,
    /// What answers a queue's question to the operator (`#queue-truth` 9/12), shared with the
    /// exec-tool handler [`RpcHandlers::attach_operator_decisions`](crate::RpcHandlers::attach_operator_decisions)
    /// fills; empty on a host with nothing attached, where an answer is refused.
    pub(crate) operator_decisions:
        Arc<OnceLock<Arc<dyn tddy_work_queue_api::api::state_sync::QueueOperatorDecisions>>>,
    /// What runs this family's stack operations, shared with the exec-tool handler
    /// [`RpcHandlers::attach_work_queue_engine`](crate::RpcHandlers::attach_work_queue_engine)
    /// fills; empty on a host with nothing attached, where a stack operation is refused.
    pub(crate) work_queue_engine: crate::exec_tool::work_queue_tools::AttachedEngine,
    /// What asks GitHub who a token belongs to, for a schedule's commit identity.
    account_identity_probe: Option<
        tddy_session_lifecycle::connection_service::session_acting_identity::AccountIdentityProbe,
    >,
    /// Where a move of a work item is published for its queue's owner (`#workqueue` 8/14); `None`
    /// on a host with no bus.
    notification_bus: Option<activity::SessionPublisher>,
    /// The bounded, coalescing lanes `QueryBranch`'s blocking legs run in, so its polling cannot
    /// fill the blocking pool the rest of the daemon needs.
    query_branch_lanes: blocking_lane::QueryBranchLanes,
    /// Where this host stages pre-session uploads — the staged arm of an attach fetches from the
    /// root the uploader wrote to.
    staging_base_dir: std::path::PathBuf,
    /// This host's documents: an attach resolves its source and deletes a consumed staged upload
    /// through them.
    host_documents: Arc<dyn HostDocuments>,
    /// Settles the queue fetch's SSH key before git runs (`#key-unlock` 5/7); `None` fetches as
    /// before.
    git_key_gate: Option<Arc<dyn tddy_worktree_service_api::api::git_key_gate::GitKeyGate>>,
    /// The host's worktree operations; `None` refuses, by name, the work that needs them.
    worktrees: Option<Arc<dyn tddy_worktree_service_api::api::host_worktrees::HostWorktrees>>,
    /// What runs a push of a node's worktree; `None` refuses it by name.
    git_ops: Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>>,
}

impl WorkQueueRpcHandler {
    /// A handler sharing `host`'s state — the same credential vaults, idle tracker and peer routing.
    #[must_use]
    pub fn from_host(host: &DaemonSessionHost) -> Self {
        Self {
            config: host.config().clone(),
            user_resolver: host.user_resolver(),
            tddy_data_dir: host.tddy_data_dir().to_path_buf(),
            user_dirs: host.user_dirs(),
            fs: host.fs(),
            git: host.git(),
            host_git: host.host_git(),
            session_worktrees: host.session_worktree_git(),
            session_records: host.session_records(),
            credential_vaults: host.credential_vaults(),
            github_cli: host.github_cli(),
            forked_gh: Default::default(),
            rpc_activity: host.rpc_activity(),
            peer_routing: host.peer_routing(),
            terminals: host.terminal_sessions(),
            pull_requests: Arc::new(host.clone()),
            queue_pr_syncs: Arc::new(OnceLock::new()),
            session_token_signer: host.session_token_signer(),
            work_queue_github: Arc::new(OnceLock::new()),
            holds_refresh: Arc::new(OnceLock::new()),
            operator_decisions: Arc::new(OnceLock::new()),
            work_queue_engine: Default::default(),
            account_identity_probe: host.account_identity_probe(),
            notification_bus: host.notification_publisher(),
            query_branch_lanes: blocking_lane::QueryBranchLanes::new(),
            staging_base_dir: host.staging_base_dir(),
            host_documents: host.host_documents(),
            git_key_gate: host.git_key_gate(),
            worktrees: host.installed_worktrees(),
            git_ops: host.session_git_op_runner(),
        }
    }
}

/// Same as [`wire_same`] for blocking closures that return `anyhow::Result`.
fn wire_same_anyhow<Src: Message, Dst: Message + Default>(src: &Src) -> anyhow::Result<Dst> {
    wire_same(src).map_err(|s| anyhow::anyhow!(s.to_string()))
}

#[cfg(test)]
mod add_work_item_unit_tests;

mod annotations;
pub use annotations::parse_tone;
pub(crate) mod commit_flow;
mod decisions;
pub(crate) mod land;
mod limits;
pub(crate) mod lineage;
mod links;
mod queue_changes;
mod queue_watch;
#[cfg(test)]
mod repoint_github_token_unit_tests;
mod schedule_runner;
pub(crate) mod schedule_watch;
pub(crate) mod schedules;
#[cfg(test)]
pub(crate) mod scripted_engine;
#[cfg(test)]
mod scripted_inbox;
pub(crate) mod stack_follow;
mod status_stream;
#[cfg(test)]
mod status_stream_wake_unit_tests;
mod waves;
mod work_queue_queries;
