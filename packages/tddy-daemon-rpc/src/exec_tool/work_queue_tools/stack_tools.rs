use crate::exec_tool::work_queue_tools::github::GithubSource;
use crate::exec_tool::work_queue_tools::item_file_ops;
use crate::exec_tool::work_queue_tools::ops;
use crate::exec_tool::work_queue_tools::ops::OpEnv;
use crate::exec_tool::work_queue_tools::AttachedEngine;
use crate::exec_tool::work_queue_tools::AttachedGithub;
use crate::exec_tool::ExecToolRpcHandler;
use async_trait::async_trait;
use serde_json::Value;
use std::path::Path;
use std::path::PathBuf;
use std::sync::Arc;
use tddy_changeset_format::work_queue_store::WorkQueueRecord;
use tddy_changeset_format::work_queue_store::WorkQueueStore;
use tddy_host_service_api::api::github_cli::HostGithubCli;
use tddy_service_interface::proto::exec_tools::ExecuteToolRequest;
use tddy_session_files_api::api::host_documents::HostDocuments;
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_tool_engine::work_queue_access::WorkQueueAccess;
use tddy_tool_engine::work_queue_tools::{
    WorkQueueCaller, WorkQueueOp, WorkQueueScope, WorkQueueToolPort,
};
use tddy_worktree_service_api::api::session_pull_requests::SessionPullRequests;

/// What the blocking `op` reaches GitHub as — the tool name and vault operation the async
/// pre-gate settles — or `None` for a store-local op, an inbox read, or a schedule, which
/// ask nobody (`#vault-prompt` 5/5). Background reads stay refused while the vault is locked.
fn vault_gate_of(
    op: &WorkQueueOp,
) -> Option<(&'static str, tddy_accounts_api::api::VaultOperation)> {
    use tddy_accounts_api::api::VaultOperation;
    use tddy_tool_engine::work_queue_tools as tools;
    match op {
        WorkQueueOp::ReadPr { .. } => Some((tools::PR_READ, VaultOperation::WorkQueue)),
        WorkQueueOp::PrComments { .. } => Some((tools::PR_COMMENTS, VaultOperation::WorkQueue)),
        WorkQueueOp::SearchPrs { .. } => Some((tools::PR_SEARCH, VaultOperation::WorkQueue)),
        WorkQueueOp::UpdatePlanned { sync_pr, .. } => {
            sync_pr.then_some((tools::PR_UPDATE_PLANNED, VaultOperation::WorkQueue))
        }
        WorkQueueOp::Adopt { .. } => Some((tools::PR_ADOPT, VaultOperation::WorkQueue)),
        WorkQueueOp::AssignPr { .. } => Some((
            tddy_tool_engine::work_item_link_tools::WORK_ITEM_ASSIGN_PR,
            VaultOperation::WorkQueue,
        )),
        WorkQueueOp::OpenPr { .. } => Some((
            tddy_tool_engine::work_item_open_pr_tools::WORK_ITEM_OPEN_PR,
            VaultOperation::WorkQueue,
        )),
        _ => None,
    }
}

/// [`WorkQueueToolPort`] over this host's stacks, for one caller.
pub(in crate::exec_tool) struct DaemonStackTools {
    /// The filesystem port every session-directory, changeset and project read of this
    /// handler runs through, shared with the daemon that serves it.
    pub(super) fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The git this host runs, resolved at each use; the work-item git tools read it too.
    pub(in crate::exec_tool) git: tddy_git_exec_contract::GitResolver,
    /// The host's git operations; `None` refuses, by name, the work that needs them.
    pub(in crate::exec_tool) host_git: crate::HostGitSlot,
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
    pub(super) github_cli: Arc<dyn HostGithubCli>,
    /// The `gh` the account access of a schedule's watcher asks, as the daemon forks it.
    pub(super) forked_gh: Arc<dyn HostGithubCli>,
    pub(super) github: AttachedGithub,
    /// What evaluates the queue's readiness holds again once its limits are edited; `None` on a
    /// host with nothing attached.
    pub(super) holds_refresh: Option<Arc<dyn tddy_work_queue_api::api::state_sync::HoldsRefresh>>,
    /// What runs the stack's operations.
    pub(in crate::exec_tool) engine: AttachedEngine,
    /// What asks GitHub who a token belongs to, for a schedule's commit identity.
    pub(super) identity_probe: Option<
        tddy_session_lifecycle::connection_service::session_acting_identity::AccountIdentityProbe,
    >,
    /// The inbox and project credentials a queue's status is read through (`#workqueue` 6/14).
    pub(super) pull_requests: Arc<dyn SessionPullRequests>,
    /// The PR sync of the queue's items — an assigned PR's state is kept on its item; `None` on
    /// a host with no GitHub inbox.
    pub(super) queue_pr_syncs: Option<Arc<dyn tddy_work_queue_api::api::state_sync::QueuePrSyncs>>,
    /// What asks and withdraws a question to the operator (`#queue-truth` 9/12); `None` on a host
    /// with nothing attached, where those tools are refused.
    pub(super) operator_decisions:
        Option<Arc<dyn tddy_work_queue_api::api::state_sync::QueueOperatorDecisions>>,
    /// What writes a session's report to its own item (`#queue-truth` 11/12); `None` on a host
    /// with nothing attached, where that tool is refused.
    pub(super) session_reports:
        Option<Arc<dyn tddy_work_queue_api::api::state_sync::QueueSessionReports>>,
    pub(super) caller_session_id: String,
    pub(super) session_token: String,
    /// The host's worktree operations, which a schedule's conditions are read with.
    pub(super) worktrees:
        Option<Arc<dyn tddy_worktree_service_api::api::host_worktrees::HostWorktrees>>,
    /// What runs a push of an item's worktree; `None` refuses it by name.
    pub(super) git_ops:
        Option<Arc<dyn tddy_worktree_service_api::api::session_git_ops::SessionGitOpRunner>>,
    /// The live terminals, which say whether an item's session is running.
    pub(super) terminals:
        tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore,
    /// Where a firing schedule's outcomes are published for the queue's owner (`#workqueue` 14/14).
    pub(super) notification_bus: Option<crate::work_queue::activity::SessionPublisher>,
    /// Who a schedule this caller arms is watched as (`#workqueue` 14/14), and the vaults and
    /// resolver its identity is built from.
    pub(super) armer: crate::work_queue::schedule_watch::Armer,
    /// What a locked vault is settled with before a GitHub-reaching op runs (`#vault-prompt`
    /// 5/5); `None` reads the vault as it stands, as before. Schedule firings and other
    /// background reads never settle: they stay refused while the vault is locked.
    pub(super) settle: Option<tddy_agent_launch::session_vault_settle::SessionVaultSettle>,
    pub(super) vaults: Option<Arc<dyn tddy_credentials_api::api::CredentialVaults>>,
    pub(super) user_resolver: tddy_daemon_kernel_api::api::SessionUserResolver,
    /// The daemon's data root and staging base — where a work item file's sources are resolved.
    pub(super) tddy_data_dir: PathBuf,
    pub(super) user_dirs: Arc<dyn tddy_daemon_kernel_api::api::UserDirs>,
    pub(super) staging_base_dir: PathBuf,
    /// This host's documents, a work item file's sources among them.
    pub(super) host_documents: Arc<dyn HostDocuments>,
    /// The host's policy cap a work item file may not exceed.
    pub(super) max_attachment_bytes: u64,
}

#[async_trait]
impl WorkQueueToolPort for DaemonStackTools {
    fn daemon_instance_id(&self) -> String {
        self.daemon_instance_id.clone()
    }

    async fn list_stacks(&self, project_id: &str) -> Result<Vec<WorkQueueRecord>, String> {
        self.store.list(project_id).map_err(|e| e.to_string())
    }

    async fn access_to(
        &self,
        caller: &WorkQueueCaller,
        queue_id: &str,
    ) -> Result<WorkQueueAccess, String> {
        tddy_tool_engine::work_queue_tools::caller_records::access_to_queue_here(
            &self.fs,
            &self.sessions_base,
            caller,
            queue_id,
        )
    }

    async fn run_stack_op(&self, scope: &WorkQueueScope, op: WorkQueueOp) -> Result<Value, String> {
        let env = OpEnv {
            store: self.store.clone(),
            project_id: scope.project_id.clone(),
            queue_id: scope.queue_id.clone(),
            sessions_base: self.sessions_base.clone(),
            engine: self.engine.clone(),
        };
        let github = GithubSource {
            fs: std::sync::Arc::clone(&self.fs),
            git: std::sync::Arc::clone(&self.git),
            host_git: self.host_git.clone(),
            projects_dir: self.store.projects_dir().to_path_buf(),
            project_id: scope.project_id.clone(),
            os_user: self.os_user.clone(),
            identity: self.identity.clone(),
            github_cli: self.github_cli.clone(),
            clients: self.github.clone(),
        };
        if matches!(op, WorkQueueOp::Status) {
            return self.status_through_inbox(env, github).await;
        }
        if matches!(op, WorkQueueOp::Graph) {
            return self.graph_through_inbox(env, github).await;
        }
        if let WorkQueueOp::Inbox { .. } | WorkQueueOp::Outbox { .. } = &op {
            return self.commit_flow_through_inbox(env, github, op).await;
        }
        if let WorkQueueOp::AskOperator { .. } | WorkQueueOp::WithdrawQuestion { .. } = &op {
            let decisions = self.operator_decisions.as_ref().ok_or_else(|| {
                "this host was given no operator questions: nothing is attached to keep them"
                    .to_string()
            })?;
            let queue_id = env
                .queue_id
                .clone()
                .ok_or_else(|| "the call names no work queue".to_string())?;
            let bodies = Arc::new(super::decision_ops::ProjectPrBodies::new(Box::new(
                move || github.client(),
            )));
            return super::decision_ops::run(decisions, &self.os_user, &queue_id, bodies, op).await;
        }
        if let WorkQueueOp::Report { .. } = &op {
            let reports = self.session_reports.as_ref().ok_or_else(|| {
                "this host was given no session reports: nothing is attached to keep them"
                    .to_string()
            })?;
            let queue_id = env
                .queue_id
                .clone()
                .ok_or_else(|| "the call names no work queue".to_string())?;
            return super::report_ops::run(
                reports,
                &env,
                &self.os_user,
                &self.caller_session_id,
                &queue_id,
                op,
            )
            .await;
        }
        if let WorkQueueOp::Schedule { .. }
        | WorkQueueOp::ScheduleWave { .. }
        | WorkQueueOp::Unschedule { .. }
        | WorkQueueOp::Schedules = &op
        {
            return self.schedules_through_inbox(env, github, op).await;
        }
        if let WorkQueueOp::Group(group_op) = op {
            return self.group_op_through_inbox(env, github, group_op).await;
        }
        if let WorkQueueOp::AttachFile { .. }
        | WorkQueueOp::DetachFile { .. }
        | WorkQueueOp::ListFiles { .. } = &op
        {
            let files = item_file_ops::FileEnv {
                os_user: self.os_user.clone(),
                user_dirs: Arc::clone(&self.user_dirs),
                tddy_data_dir: self.tddy_data_dir.clone(),
                staging_base_dir: self.staging_base_dir.clone(),
                max_attachment_bytes: self.max_attachment_bytes,
                host_documents: Arc::clone(&self.host_documents),
            };
            let git = (self.git)().map_err(|e| e.to_string())?;
            return item_file_ops::run(&self.fs, &git, &env, &files, op).await;
        }
        // A locked vault is asked for and waited on before the blocking work, so a
        // GitHub-reaching op reads an open one (`#vault-prompt` 5/5). Store-local ops, inbox
        // reads and schedules ask nobody; an owner the token does not name, or a project the
        // row cannot name, fails inside, as before.
        if let Some((tool, operation)) = vault_gate_of(&op) {
            if let Ok(Some(project)) = tddy_projects::project_storage::find_project_on(
                self.fs.as_ref(),
                &self.store.projects_dir(),
                &scope.project_id,
            ) {
                if let Some(owner) = (self.user_resolver)(&self.session_token) {
                    super::super::vault_pre_gate::settle_before_github(
                        self.settle.as_ref(),
                        &project,
                        &owner,
                        &self.caller_session_id,
                        tool,
                        operation,
                    )
                    .await
                    .map_err(|status| status.message().to_string())?;
                }
            }
        }
        // The store's locks, git and GitHub are all blocking.
        let pr_sync_due = matches!(
            &op,
            WorkQueueOp::AssignPr { .. }
                | WorkQueueOp::OpenPr { .. }
                | WorkQueueOp::UnassignPr { .. }
                | WorkQueueOp::DeletePlanned { .. }
        );
        let limits_set = matches!(&op, WorkQueueOp::SetLimits(_));
        let sync_env = env.clone();
        let fs = std::sync::Arc::clone(&self.fs);
        let outcome = tokio::task::spawn_blocking(move || ops::run(&fs, &env, &github, op))
            .await
            .map_err(|e| format!("the stack operation failed to finish: {e}"))??;
        // An edit that changed which PRs the queue's items carry also changes which PRs the queue
        // keeps on their items: the PRs now assigned synced, the ones no longer assigned dropped.
        if pr_sync_due {
            self.sync_queue_prs(&sync_env).await;
        }
        // New limits can hold or release items at once: their holds are evaluated again.
        if limits_set {
            if let (Some(refresh), Some(queue_id)) =
                (self.holds_refresh.as_ref(), sync_env.queue_id.as_deref())
            {
                refresh.refresh_holds(&self.os_user, queue_id).await;
            }
        }
        Ok(outcome)
    }
}

impl ExecToolRpcHandler {
    /// [`DaemonStackTools`] over this host for `req`'s caller, whose sessions are `os_user`'s in
    /// `sessions_base`.
    pub(in crate::exec_tool) fn work_queue_tool_port(
        &self,
        req: &ExecuteToolRequest,
        os_user: String,
        sessions_base: &Path,
    ) -> DaemonStackTools {
        DaemonStackTools {
            fs: std::sync::Arc::clone(&self.fs),
            git: std::sync::Arc::clone(&self.git),
            host_git: self.host_git.clone(),
            store: WorkQueueStore::with_fs(sessions_base, std::sync::Arc::clone(&self.fs)),
            sessions_base: sessions_base.to_path_buf(),
            os_user,
            daemon_instance_id:
                tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(
                    &self.config,
                ),
            identity: SessionAccountAccess::new(
                &self.fs,
                self.project_home_host.credential_vaults.clone(),
                self.user_resolver.clone(),
                &req.session_token,
            )
            .with_host_user_probe(self.project_home_host.account_identity_probe.clone())
            .with_github_cli(crate::forked_gh::attached(
                &self.project_home_host.forked_gh,
            )),
            github_cli: self.project_home_host.github_cli.clone(),
            forked_gh: crate::forked_gh::attached(&self.project_home_host.forked_gh),
            github: self.project_home_host.work_queue_github.get().cloned(),
            holds_refresh: self.project_home_host.holds_refresh.get().cloned(),
            engine: self.work_queue_engine_cell(),
            identity_probe: self.project_home_host.account_identity_probe.clone(),
            pull_requests: Arc::clone(&self.project_home_host.pull_requests),
            queue_pr_syncs: self.project_home_host.queue_pr_syncs.get().cloned(),
            operator_decisions: self.project_home_host.operator_decisions.get().cloned(),
            session_reports: self.project_home_host.session_reports.get().cloned(),
            caller_session_id: req.session_id.clone(),
            session_token: req.session_token.clone(),
            worktrees: self.project_home_host.worktrees.clone(),
            git_ops: self.project_home_host.git_ops.clone(),
            terminals: self.project_home_host.terminals.clone(),
            notification_bus: self.project_home_host.notification_bus.clone(),
            vaults: self.project_home_host.credential_vaults.clone(),
            user_resolver: self.user_resolver.clone(),
            armer: match (
                &self.project_home_host.session_token_signer,
                (self.user_resolver)(&req.session_token),
            ) {
                (Some(signer), Some(login)) => {
                    crate::work_queue::schedule_watch::Armer::signed(signer.clone(), &login)
                }
                _ => crate::work_queue::schedule_watch::Armer::Caller(req.session_token.clone()),
            },
            tddy_data_dir: self.tddy_data_dir.clone(),
            user_dirs: Arc::clone(&self.user_dirs),
            staging_base_dir: self.staging_base_dir.clone(),
            host_documents: Arc::clone(&self.host_documents),
            max_attachment_bytes: self.config.max_attachment_bytes,
            settle: self.session_vault_settle.clone(),
        }
    }
}
