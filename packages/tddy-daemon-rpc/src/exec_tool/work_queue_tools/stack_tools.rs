use crate::exec_tool::work_queue_tools::WorkQueueGithubClients;
use std::path::PathBuf;
use std::sync::Arc;
use tddy_core::work_queue_store::WorkQueueStore;
use tddy_host_service::GithubCli;
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_worktree_service::pull_request_view::SessionPullRequests;

/// [`WorkQueueToolPort`] over this host's stacks, for one caller.
pub(in crate::exec_tool) struct DaemonStackTools {
    /// This host's stacks, `<sessions base>/projects/<project_id>/stacks/<queue_id>.yaml`.
    pub(super) store: WorkQueueStore,
    /// The caller's sessions, where a node's child session is read.
    pub(super) sessions_base: PathBuf,
    pub(super) os_user: String,
    /// This host, as the eligible-daemon roster names it.
    pub(super) daemon_instance_id: String,
    /// The signed-in person's vault, which the project's assigned GitHub account is read from.
    pub(super) identity: SessionAccountAccess,
    /// The `gh` a Local gh project's token is asked of.
    pub(super) github_cli: GithubCli,
    pub(super) github: Arc<dyn WorkQueueGithubClients>,
    /// The inbox and project credentials a queue's status is read through (`#workqueue` 6/14).
    pub(super) pull_requests: Arc<dyn SessionPullRequests>,
    /// The PR watcher — a PR assigned to an item is watched for the queue's owner; `None`
    /// on a host with no GitHub inbox.
    pub(super) pr_watcher: Option<Arc<tddy_session_activity::pr_activity::PrWatcher>>,
    pub(super) caller_session_id: String,
    pub(super) session_token: String,
    /// The live terminals, which say whether an item's session is running.
    pub(super) terminals:
        tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore,
    /// Where a firing schedule's outcomes are published for the queue's owner (`#workqueue` 14/14).
    pub(super) notification_bus:
        Option<Arc<tddy_session_activity::session_notifications::SessionNotificationBus>>,
    /// Who a schedule this caller arms is watched as (`#workqueue` 14/14), and the vaults and
    /// resolver its identity is built from.
    pub(super) armer: crate::work_queue::schedule_watch::Armer,
    pub(super) vaults: Option<Arc<tddy_credentials::SessionVaults>>,
    pub(super) user_resolver: tddy_daemon_kernel::SessionUserResolver,
    /// The daemon's data root and staging base — where a work item file's sources are resolved.
    pub(super) tddy_data_dir: PathBuf,
    pub(super) staging_base_dir: PathBuf,
    /// The host's policy cap a work item file may not exceed.
    pub(super) max_attachment_bytes: u64,
}
