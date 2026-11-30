//! The PR-stack plan and read tools ([`tddy_tool_engine::work_queue_tools`]) answered on this daemon
//! (`#orchestrators` 7/11).
//!
//! A stack tool is routed here from `run_locally`, ahead of the local runner, as the project-home
//! tools are. The caller is classified from its own records ([`work_queue_caller_of`]), by role alone:
//! an orchestrator-role session (its changeset's `queue_id` being its own, default stack), or a
//! session bound to a node of a stack. No recipe is read (developer, 2026-11-14). A
//! session with none of those roles, or calling a tool its role is not offered, is refused as
//! permission denied. A call whose `daemon_instance_id` names another host is forwarded whole to
//! that host, which serves it for its own stacks once the caller's owner confirms the caller, one
//! hop as the project-home tools are (`project_home_remote`).
//!
//! The work is [`DaemonStackTools`]: the host's [`WorkQueueStore`] (`<sessions base>/projects`),
//! `tddy_work_queue`'s stack operations and PR reads over it, and GitHub reached as the **project's
//! account** — the token the project row's assignment (or its Local gh) resolves, never the calling
//! session's, which a read-only session does not have.
//!
//! Feature doc: docs/ft/coder/pr-stacking.md § PR-management tools.
//! PRD: docs/ft/coder/1-WIP/PRD-2026-11-10-stack-plan-tools.md.

mod github;
mod ops;
mod shape;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tddy_core::work_queue_store::{WorkQueueRecord, WorkQueueStore};
use tddy_github::pr_api::{GithubPrApi, GithubPrInsightApi, RealGithubPrApi};
use tddy_host_service::GithubCli;
use tddy_rpc::Status;
use tddy_service::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_tool_engine::work_queue_access::WorkQueueAccess;
use tddy_tool_engine::work_queue_tools::{
    execute_stack_tool, is_stack_tool_offered_to, WorkQueueCaller, WorkQueueOp, WorkQueueScope,
    WorkQueueToolPort,
};
use tddy_tool_engine::ToolOutcome;
use tddy_worktree_service::pull_request_view::SessionPullRequests;

use super::project_home::caller::record_call;
use super::ExecToolRpcHandler;
use github::GithubSource;
use ops::OpEnv;

/// A GitHub client a stack tool calls through: the lifecycle operations and the reads, for one
/// repository, authenticated as one account.
pub trait WorkQueueGithub: GithubPrApi + GithubPrInsightApi {}

impl<T: GithubPrApi + GithubPrInsightApi + ?Sized> WorkQueueGithub for T {}

/// How the stack tools reach GitHub: a client for a project's repository, authenticated as the
/// project account's token. The daemon's own is [`RealWorkQueueGithubClients`]; a suite attaches
/// another with [`RpcHandlers::attach_stack_github`](crate::RpcHandlers::attach_stack_github).
pub trait WorkQueueGithubClients: Send + Sync {
    /// A client for `repo` (`owner/repo`) sending `token` — the project account's.
    fn client_for(&self, repo: &str, token: &str) -> Box<dyn WorkQueueGithub>;
}

/// The GitHub REST API itself.
pub struct RealWorkQueueGithubClients;

impl WorkQueueGithubClients for RealWorkQueueGithubClients {
    fn client_for(&self, repo: &str, token: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(RealGithubPrApi::with_token(repo, token))
    }
}

/// A vault-token GitHub client that remembers GitHub's rejections: every call GitHub answers by
/// refusing the token (HTTP 401) is recorded against the vault owner — what `GetAuthStatus`
/// reports as sign-in-again — and the error is returned unchanged.
///
/// Only vault-token clients are wrapped: a Local gh project's `gh` token is the host's, not the
/// vault's, so its 401 says nothing about the sign-in. Changeset
/// docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md (D3).
pub(crate) struct RecordingGithubClient {
    inner: Box<dyn WorkQueueGithub>,
    identity: SessionAccountAccess,
}

impl RecordingGithubClient {
    /// Serve `client`'s calls, recording the 401s against the vault `identity` belongs to.
    pub(crate) fn wrap_vault_client(
        client: Box<dyn WorkQueueGithub>,
        identity: SessionAccountAccess,
    ) -> Box<dyn WorkQueueGithub> {
        Box::new(Self {
            inner: client,
            identity,
        })
    }

    /// Record `error` against the vault owner when it is GitHub refusing the token.
    fn note_rejection(&self, error: &tddy_core::WorkflowError) {
        let problem = error.to_string();
        if tddy_github::github_rest_common::is_rejected_credential(&problem) {
            self.identity.report_github_rejection(&problem);
        }
    }

    /// Run `call`, recording a rejected credential and returning the outcome unchanged.
    fn checked<T>(
        &self,
        call: impl FnOnce(&dyn WorkQueueGithub) -> Result<T, tddy_core::WorkflowError>,
    ) -> Result<T, tddy_core::WorkflowError> {
        let outcome = call(&*self.inner);
        if let Err(error) = &outcome {
            self.note_rejection(error);
        }
        outcome
    }
}

impl GithubPrApi for RecordingGithubClient {
    fn get_open_pr(
        &self,
        head_branch: &str,
    ) -> Result<Option<tddy_github::pr_api::PrRef>, tddy_core::WorkflowError> {
        self.checked(|client| client.get_open_pr(head_branch))
    }
    fn get_pr_by_head(&self, head_branch: &str) -> tddy_github::pr_api::PrLookupOutcome {
        self.inner.get_pr_by_head(head_branch)
    }
    fn merge_pr(&self, number: u64) -> Result<String, tddy_core::WorkflowError> {
        self.checked(|client| client.merge_pr(number))
    }
    fn patch_pr_base(&self, number: u64, new_base: &str) -> Result<(), tddy_core::WorkflowError> {
        self.checked(|client| client.patch_pr_base(number, new_base))
    }
    fn create_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, tddy_core::WorkflowError> {
        self.checked(|client| client.create_pr(head, base, title, body))
    }
    fn disable_auto_merge(&self, number: u64) -> Result<(), tddy_core::WorkflowError> {
        self.checked(|client| client.disable_auto_merge(number))
    }
    fn close_pr(&self, number: u64) -> Result<(), tddy_core::WorkflowError> {
        self.checked(|client| client.close_pr(number))
    }
}

impl GithubPrInsightApi for RecordingGithubClient {
    fn get_pr(
        &self,
        number: u64,
    ) -> Result<tddy_github::pr_api::PrDetail, tddy_core::WorkflowError> {
        self.checked(|client| client.get_pr(number))
    }
    fn list_pr_files(
        &self,
        number: u64,
    ) -> Result<Vec<tddy_github::pr_api::PrFile>, tddy_core::WorkflowError> {
        self.checked(|client| client.list_pr_files(number))
    }
    fn list_check_runs(
        &self,
        head_sha: &str,
    ) -> Result<Vec<tddy_github::pr_api::CheckRun>, tddy_core::WorkflowError> {
        self.checked(|client| client.list_check_runs(head_sha))
    }
    fn list_reviews(
        &self,
        number: u64,
    ) -> Result<Vec<tddy_github::pr_api::PrReview>, tddy_core::WorkflowError> {
        self.checked(|client| client.list_reviews(number))
    }
    fn list_review_comments(
        &self,
        number: u64,
    ) -> Result<Vec<tddy_github::pr_api::PrReviewComment>, tddy_core::WorkflowError> {
        self.checked(|client| client.list_review_comments(number))
    }
    fn list_issue_comments(
        &self,
        number: u64,
    ) -> Result<Vec<tddy_github::pr_api::PrIssueComment>, tddy_core::WorkflowError> {
        self.checked(|client| client.list_issue_comments(number))
    }
    fn search_prs(
        &self,
        query: &tddy_github::pr_api::PrSearchQuery,
    ) -> Result<Vec<tddy_github::pr_api::PrSearchHit>, tddy_core::WorkflowError> {
        self.checked(|client| client.search_prs(query))
    }
    fn patch_pr_title_body(
        &self,
        number: u64,
        title: Option<&str>,
        body: Option<&str>,
    ) -> Result<(), tddy_core::WorkflowError> {
        self.checked(|client| client.patch_pr_title_body(number, title, body))
    }
}

/// `session_id` as a caller on this host, with the access its records give it (it owns a queue, or an
/// item of one links to it); `None` for a session offered no work tool. A session whose records
/// cannot be read is refused: its access cannot be known.
pub(super) fn work_queue_caller_of(
    sessions_base: &Path,
    session_id: &str,
) -> Result<Option<(WorkQueueCaller, WorkQueueAccess)>, Status> {
    tddy_tool_engine::work_queue_tools::caller_records::work_queue_caller_from_records(
        sessions_base,
        session_id,
    )
    .map_err(|e| Status::permission_denied(format!("the stack tools are refused: {e}")))
}

impl ExecToolRpcHandler {
    /// Serve `req`'s stack tool: classify the caller, refuse a caller its role does not entitle,
    /// forward a call naming another host, else run it on this host's stacks and record the call.
    pub(super) async fn run_stack_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        if let Some(answered) = self
            .forwarded_to_the_queues_host(req, sessions_base)
            .await?
        {
            return Ok(answered);
        }
        let tool = &req.tool_name;
        let (caller, access) = work_queue_caller_of(sessions_base, &req.session_id)?.ok_or_else(|| {
            Status::permission_denied(format!(
                "tool {tool} is served only to a session that owns a work queue, or one an item of a \
                 work queue links to"
            ))
        })?;
        if !is_stack_tool_offered_to(access, tool) {
            return Err(Status::permission_denied(format!(
                "tool {tool} is not offered to a session that is only addressed by a work queue: it \
                 may read a queue's status and its pull requests only"
            )));
        }
        let response = match self.served_on_target_host(req).await? {
            Some(answered) => answered,
            None => {
                let os_user = self.os_user_of(&req.session_token)?;
                let port = self.work_queue_tool_port(req, os_user, sessions_base);
                response_of(execute_stack_tool(&port, &caller, tool, &req.args_json).await)
            }
        };
        record_call(sessions_base, req, &response);
        Ok(response)
    }

    /// Forward `req` whole to the host its `daemon_instance_id` names when it names a queue there
    /// (`names_a_queue_on_another_host`), recording the call: that host decides the caller's access
    /// from the queue it holds, which this host has no record of (`#workqueue` 5/14). `None` for any
    /// other call, which this host checks itself.
    pub(super) async fn forwarded_to_the_queues_host(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<Option<ExecuteToolResponse>, Status> {
        let here = tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(&self.config);
        if !tddy_tool_engine::work_queue_access::names_a_queue_on_another_host(
            &req.args_json,
            &here,
        ) {
            return Ok(None);
        }
        let Some(answered) = self.served_on_target_host(req).await? else {
            return Ok(None);
        };
        record_call(sessions_base, req, &answered);
        Ok(Some(answered))
    }

    /// Serve a stack tool called by a session another host holds — forwarded here by that host,
    /// which holds the stack's owner's side of the call — once the daemon that owns the session has
    /// confirmed it holds an orchestrator role. Such a caller owns no stack here, so a call must name
    /// the stack it acts on.
    pub(super) async fn serve_stack_tool_for_caller_held_elsewhere(
        &self,
        req: &ExecuteToolRequest,
        caller: WorkQueueCaller,
        os_user: String,
        sessions_base: &Path,
    ) -> ExecuteToolResponse {
        let port = self.work_queue_tool_port(req, os_user, sessions_base);
        response_of(execute_stack_tool(&port, &caller, &req.tool_name, &req.args_json).await)
    }

    /// [`DaemonStackTools`] over this host for `req`'s caller, whose sessions are `os_user`'s in
    /// `sessions_base`.
    pub(super) fn work_queue_tool_port(
        &self,
        req: &ExecuteToolRequest,
        os_user: String,
        sessions_base: &Path,
    ) -> DaemonStackTools {
        DaemonStackTools {
            store: WorkQueueStore::new(sessions_base),
            sessions_base: sessions_base.to_path_buf(),
            os_user,
            daemon_instance_id: tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(
                &self.config,
            ),
            identity: SessionAccountAccess::new(
                self.project_home_host.credential_vaults.clone(),
                self.user_resolver.clone(),
                &req.session_token,
            ),
            github_cli: self.project_home_host.github_cli.clone(),
            github: self
                .project_home_host
                .work_queue_github
                .get()
                .cloned()
                .unwrap_or_else(|| Arc::new(RealWorkQueueGithubClients)),
            pull_requests: Arc::clone(&self.project_home_host.pull_requests),
            pr_watcher: self.project_home_host.pr_watcher.clone(),
            caller_session_id: req.session_id.clone(),
            session_token: req.session_token.clone(),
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
            staging_base_dir: self.staging_base_dir.clone(),
            max_attachment_bytes: self.config.max_attachment_bytes,
        }
    }
}

/// The answer a tool's outcome is on the wire.
fn response_of(outcome: ToolOutcome) -> ExecuteToolResponse {
    ExecuteToolResponse {
        result_json: outcome.result_json,
        is_error: outcome.is_error,
        error_message: outcome.error_message,
        job_id: outcome.job_id,
        job_running: outcome.job_running,
    }
}

/// [`WorkQueueToolPort`] over this host's stacks, for one caller.
pub(super) struct DaemonStackTools {
    /// This host's stacks, `<sessions base>/projects/<project_id>/stacks/<queue_id>.yaml`.
    store: WorkQueueStore,
    /// The caller's sessions, where a node's child session is read.
    sessions_base: PathBuf,
    os_user: String,
    /// This host, as the eligible-daemon roster names it.
    daemon_instance_id: String,
    /// The signed-in person's vault, which the project's assigned GitHub account is read from.
    identity: SessionAccountAccess,
    /// The `gh` a Local gh project's token is asked of.
    github_cli: GithubCli,
    github: Arc<dyn WorkQueueGithubClients>,
    /// The inbox and project credentials a queue's status is read through (`#workqueue` 6/14).
    pull_requests: Arc<dyn SessionPullRequests>,
    /// The PR watcher — a PR assigned to an item is watched for the queue's owner; `None`
    /// on a host with no GitHub inbox.
    pr_watcher: Option<Arc<tddy_session_activity::pr_activity::PrWatcher>>,
    caller_session_id: String,
    session_token: String,
    /// The live terminals, which say whether an item's session is running.
    terminals: tddy_session_lifecycle::terminal_session_adapter::DaemonTerminalSessionStore,
    /// Where a firing schedule's outcomes are published for the queue's owner (`#workqueue` 14/14).
    notification_bus:
        Option<Arc<tddy_session_activity::session_notifications::SessionNotificationBus>>,
    /// Who a schedule this caller arms is watched as (`#workqueue` 14/14), and the vaults and
    /// resolver its identity is built from.
    armer: crate::work_queue::schedule_watch::Armer,
    vaults: Option<Arc<tddy_credentials::SessionVaults>>,
    user_resolver: tddy_daemon_kernel::SessionUserResolver,
    /// The daemon's data root and staging base — where a work item file's sources are resolved.
    tddy_data_dir: PathBuf,
    staging_base_dir: PathBuf,
    /// The host's policy cap a work item file may not exceed.
    max_attachment_bytes: u64,
}

mod item_file_ops;
mod queue_legs;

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
        };
        let github = GithubSource {
            projects_dir: self.store.projects_dir().to_path_buf(),
            project_id: scope.project_id.clone(),
            os_user: self.os_user.clone(),
            identity: self.identity.clone(),
            github_cli: self.github_cli.clone(),
            clients: Arc::clone(&self.github),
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
        if let WorkQueueOp::Schedule { .. }
        | WorkQueueOp::ScheduleWave { .. }
        | WorkQueueOp::Unschedule { .. }
        | WorkQueueOp::Schedules = &op
        {
            return self.schedules_through_inbox(env, github, op).await;
        }
        if let WorkQueueOp::AttachFile { .. }
        | WorkQueueOp::DetachFile { .. }
        | WorkQueueOp::ListFiles { .. } = &op
        {
            let files = item_file_ops::FileEnv {
                os_user: self.os_user.clone(),
                tddy_data_dir: self.tddy_data_dir.clone(),
                staging_base_dir: self.staging_base_dir.clone(),
                max_attachment_bytes: self.max_attachment_bytes,
            };
            return item_file_ops::run(&env, &files, op).await;
        }
        // The store's locks, git and GitHub are all blocking.
        let pr_sync_due = matches!(
            &op,
            WorkQueueOp::AssignPr { .. }
                | WorkQueueOp::UnassignPr { .. }
                | WorkQueueOp::DeletePlanned { .. }
        );
        let sync_env = env.clone();
        let outcome = tokio::task::spawn_blocking(move || ops::run(&env, &github, op))
            .await
            .map_err(|e| format!("the stack operation failed to finish: {e}"))??;
        // An edit that changed which PRs the queue's items carry also changes what its owner
        // watches: the PRs now assigned subscribed, the ones no longer assigned unsubscribed.
        if pr_sync_due {
            self.sync_queue_pr_watches(&sync_env).await;
        }
        Ok(outcome)
    }
}

impl DaemonStackTools {
    /// After an edit changed which PRs the queue's items carry, make the queue owner's PR
    /// subscriptions match them: every PR now assigned subscribed (its baseline read; a PR whose
    /// baseline cannot be read is logged and retried at the next edit), every PR no longer
    /// assigned unsubscribed. Best effort — the queue itself is the source of truth, so a failure
    /// here changes no answer.
    async fn sync_queue_pr_watches(&self, env: &OpEnv) {
        use std::collections::{HashMap, HashSet};
        use tddy_session_activity::pr_activity::PrRepo;

        let Some(watcher) = &self.pr_watcher else {
            return;
        };
        let Some(owner) = &env.queue_id else {
            return;
        };
        let Ok(stack) = env.stack() else {
            return;
        };
        // The PRs still assigned, grouped by the repository each is on, as its URL names it.
        let mut assigned: HashMap<PrRepo, Vec<u64>> = HashMap::new();
        for node in &stack.nodes {
            let Some(pr) = &node.pr else {
                continue;
            };
            if let Some(repo) = pr_repo_of_url(&pr.url) {
                assigned.entry(repo).or_default().push(pr.number);
            }
        }
        // Every repository the owner still subscribes to is synced too, so one that lost its
        // last assigned PR is unsubscribed from it.
        let repos: HashSet<PrRepo> = assigned
            .keys()
            .cloned()
            .chain(
                watcher
                    .subscriptions_of(owner)
                    .into_iter()
                    .map(|(repo, _)| repo),
            )
            .collect();
        for repo in repos {
            let numbers = assigned.get(&repo).cloned().unwrap_or_default();
            watcher
                .sync_session(&self.os_user, &env.project_id, owner, &repo, &numbers)
                .await;
        }
    }
}

/// The repository a pull request's URL (`https://<host>/<owner>/<name>/pull/<n>`) names.
pub(crate) fn pr_repo_of_url(url: &str) -> Option<tddy_session_activity::pr_activity::PrRepo> {
    let after_scheme = url.split_once("://")?.1;
    let mut segments = after_scheme.split('/');
    let _host = segments.next()?;
    let owner = segments.next()?;
    let name = segments.next()?;
    if owner.is_empty() || name.is_empty() {
        return None;
    }
    Some(tddy_session_activity::pr_activity::PrRepo {
        owner: owner.to_string(),
        name: name.to_string(),
    })
}

#[cfg(test)]
mod tests;
