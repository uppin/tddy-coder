//! The PR-stack plan and read tools ([`tddy_tool_engine_session_tools::work_queue_tools`]) answered on this daemon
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

use std::path::Path;
use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tddy_github_api::api::github_rest_common::REJECTED_CREDENTIAL_ANSWER;
use tddy_github_api::api::pr_api::{
    CheckRun, GithubPrApi, GithubPrInsightApi, PrDetail, PrFile, PrIssueComment, PrLookupOutcome,
    PrRef, PrReview, PrReviewComment, PrSearchHit, PrSearchQuery,
};
use tddy_github_api::api::stacks::{GithubStack, GithubStackApi};
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::connection_service::session_acting_identity::SessionAccountAccess;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::work_queue_access::WorkQueueAccess;
#[cfg(test)]
use tddy_tool_engine_session_tools::work_queue_tools::WorkQueueOp;
use tddy_tool_engine_session_tools::work_queue_tools::{
    execute_stack_tool, is_stack_tool_offered_to, WorkQueueCaller,
};
use tddy_work_queue_api::api::engine::WorkQueueEngine;

use super::project_home::caller::record_call;
use super::ExecToolRpcHandler;
use github::GithubSource;
use ops::OpEnv;

/// A GitHub client a stack tool calls through: the lifecycle operations and the reads, for one
/// repository, authenticated as one account.
pub trait WorkQueueGithub: GithubPrApi + GithubPrInsightApi {}

impl<T: GithubPrApi + GithubPrInsightApi + ?Sized> WorkQueueGithub for T {}

/// How the stack tools reach GitHub: a client for a project's repository, authenticated as the
/// project account's token. They are attached to the daemon with
/// [`RpcHandlers::attach_stack_github`](crate::RpcHandlers::attach_stack_github); with nothing
/// attached, a call that needs GitHub is refused ([`attached_github`]).
#[async_trait]
pub trait WorkQueueGithubClients: Send + Sync {
    /// A client for `repo` (`owner/repo`) sending `token` — the project account's.
    fn client_for(&self, repo: &str, token: &str) -> Box<dyn WorkQueueGithub>;

    /// A client for `repo` that holds no credential, for a repoint that only plans.
    fn client_without_credential(&self, repo: &str) -> Box<dyn WorkQueueGithub>;

    /// The branches of the GitHub stack `branch` is in, bottom first, as `gh` in `repo_dir` tracks
    /// it; `None` for any miss.
    async fn stack_membership(&self, repo_dir: &Path, branch: &str) -> Option<Vec<String>>;

    /// `#pr-groups` 1/5: a reader of `repo`'s registered stacks sending `token`. A suite that does
    /// not script stacks keeps the default, which refuses every read.
    fn stacks_for(&self, repo: &str, token: &str) -> Box<dyn GithubStackApi> {
        let _ = token;
        Box::new(NoStacks(repo.to_string()))
    }
}

/// The stack reader of a GitHub that serves none.
struct NoStacks(String);

impl GithubStackApi for NoStacks {
    fn get_stack(
        &self,
        number: u64,
    ) -> Result<GithubStack, tddy_session_store_api::api::error::WorkflowError> {
        Err(
            tddy_session_store_api::api::error::WorkflowError::WriteFailed(format!(
                "{} serves no stack #{number}",
                self.0
            )),
        )
    }

    fn stack_of_pr(
        &self,
        pull_number: u64,
    ) -> Result<Option<GithubStack>, tddy_session_store_api::api::error::WorkflowError> {
        Err(
            tddy_session_store_api::api::error::WorkflowError::WriteFailed(format!(
                "{} serves no stack of #{pull_number}",
                self.0
            )),
        )
    }
}

/// What the daemon was given to reach GitHub with, or `None` on a host with nothing attached.
pub(crate) type AttachedGithub = Option<Arc<dyn WorkQueueGithubClients>>;

/// What a call that needs GitHub is refused with on a host nothing was attached to.
pub(crate) const NO_GITHUB_ATTACHED: &str =
    "this host was given no GitHub: nothing is attached to reach it with";

/// The clients of `github`, or the refusal of a host that has none.
pub(crate) fn attached_github(
    github: &AttachedGithub,
) -> Result<&Arc<dyn WorkQueueGithubClients>, String> {
    github
        .as_ref()
        .ok_or_else(|| NO_GITHUB_ATTACHED.to_string())
}

/// What a call that needs the work queue engine is refused with on a host nothing was attached to.
pub(crate) const NO_WORK_QUEUE_ENGINE_ATTACHED: &str =
    "this host was given no work queue engine: nothing is attached to run a stack's operations with";

/// The work queue engine this host was given, shared by everything that runs a stack operation and
/// filled after the families are built
/// ([`RpcHandlers::attach_work_queue_engine`](crate::RpcHandlers::attach_work_queue_engine)).
#[derive(Clone, Default)]
pub(crate) struct AttachedEngine(Arc<OnceLock<Arc<dyn WorkQueueEngine>>>);

impl AttachedEngine {
    /// The attached engine, or the refusal of a host that has none.
    pub(crate) fn get(&self) -> Result<Arc<dyn WorkQueueEngine>, String> {
        self.0
            .get()
            .cloned()
            .ok_or_else(|| NO_WORK_QUEUE_ENGINE_ATTACHED.to_string())
    }

    /// A cell already holding `engine`.
    #[cfg(test)]
    pub(crate) fn holding(engine: Arc<dyn WorkQueueEngine>) -> Self {
        let cell = Self::default();
        cell.attach(engine);
        cell
    }

    /// Attach `engine`; `false` when one is already attached, which is kept.
    pub(crate) fn attach(&self, engine: Arc<dyn WorkQueueEngine>) -> bool {
        self.0.set(engine).is_ok()
    }
}

/// Whether `error` (a GitHub REST failure as the client words it) is GitHub refusing the token —
/// HTTP 401 — rather than any other failure. What the daemon records as a rejected credential.
///
/// Changeset: docs/dev/1-WIP/2026-11-30-expired-github-login-indicator.md (D3)
fn is_rejected_credential(error: &str) -> bool {
    error.contains(REJECTED_CREDENTIAL_ANSWER)
}

#[cfg(test)]
mod rejected_credential_unit_tests {
    use super::is_rejected_credential;

    #[test]
    fn a_401_is_a_rejected_credential() {
        assert!(is_rejected_credential(
            "GitHub API GET https://api.github.com/user returned HTTP 401: Bad credentials"
        ));
    }

    #[test]
    fn a_404_or_a_403_is_not() {
        assert!(!is_rejected_credential(
            "GitHub API GET https://api.github.com/repos/o/r returned HTTP 404: Not Found"
        ));
        assert!(!is_rejected_credential(
            "GitHub API GET https://api.github.com/repos/o/r returned HTTP 403: rate limit"
        ));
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
    fn note_rejection(&self, error: &tddy_session_store_api::api::error::WorkflowError) {
        let problem = error.to_string();
        if is_rejected_credential(&problem) {
            self.identity.report_github_rejection(&problem);
        }
    }

    /// Run `call`, recording a rejected credential and returning the outcome unchanged.
    fn checked<T>(
        &self,
        call: impl FnOnce(
            &dyn WorkQueueGithub,
        ) -> Result<T, tddy_session_store_api::api::error::WorkflowError>,
    ) -> Result<T, tddy_session_store_api::api::error::WorkflowError> {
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
    ) -> Result<Option<PrRef>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.get_open_pr(head_branch))
    }
    fn get_pr_by_head(&self, head_branch: &str) -> PrLookupOutcome {
        self.inner.get_pr_by_head(head_branch)
    }
    fn merge_pr(
        &self,
        number: u64,
    ) -> Result<String, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.merge_pr(number))
    }
    fn merge_pr_with(
        &self,
        number: u64,
        merge_method: &str,
    ) -> Result<String, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.merge_pr_with(number, merge_method))
    }
    fn patch_pr_base(
        &self,
        number: u64,
        new_base: &str,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.patch_pr_base(number, new_base))
    }
    fn create_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.create_pr(head, base, title, body))
    }
    fn create_draft_pr(
        &self,
        head: &str,
        base: &str,
        title: &str,
        body: &str,
    ) -> Result<u64, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.create_draft_pr(head, base, title, body))
    }
    fn disable_auto_merge(
        &self,
        number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.disable_auto_merge(number))
    }
    fn close_pr(
        &self,
        number: u64,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.close_pr(number))
    }
}

impl GithubPrInsightApi for RecordingGithubClient {
    fn get_pr(
        &self,
        number: u64,
    ) -> Result<PrDetail, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.get_pr(number))
    }
    fn list_pr_files(
        &self,
        number: u64,
    ) -> Result<Vec<PrFile>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.list_pr_files(number))
    }
    fn list_check_runs(
        &self,
        head_sha: &str,
    ) -> Result<Vec<CheckRun>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.list_check_runs(head_sha))
    }
    fn list_reviews(
        &self,
        number: u64,
    ) -> Result<Vec<PrReview>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.list_reviews(number))
    }
    fn list_review_comments(
        &self,
        number: u64,
    ) -> Result<Vec<PrReviewComment>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.list_review_comments(number))
    }
    fn list_issue_comments(
        &self,
        number: u64,
    ) -> Result<Vec<PrIssueComment>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.list_issue_comments(number))
    }
    fn search_prs(
        &self,
        query: &PrSearchQuery,
    ) -> Result<Vec<PrSearchHit>, tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.search_prs(query))
    }
    fn patch_pr_title_body(
        &self,
        number: u64,
        title: Option<&str>,
        body: Option<&str>,
    ) -> Result<(), tddy_session_store_api::api::error::WorkflowError> {
        self.checked(|client| client.patch_pr_title_body(number, title, body))
    }
}

/// `session_id` as a caller on this host, with the access its records give it (it owns a queue, or an
/// item of one links to it); `None` for a session offered no work tool. A session whose records
/// cannot be read is refused: its access cannot be known.
pub(super) fn work_queue_caller_of(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    sessions_base: &Path,
    session_id: &str,
) -> Result<Option<(WorkQueueCaller, WorkQueueAccess)>, Status> {
    tddy_tool_engine_session_tools::work_queue_tools::caller_records::work_queue_caller_from_records(
        fs,
        &|fs, dir| {
            tddy_changeset_api::api::session_metadata::read_session_metadata_on(fs, dir)
                .map_err(|e| e.to_string())
        },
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
            .report_to_a_queue_on_another_host(req, sessions_base)
            .await?
        {
            return Ok(answered);
        }
        if let Some(answered) = self
            .forwarded_to_the_queues_host(req, sessions_base)
            .await?
        {
            return Ok(answered);
        }
        let tool = &req.tool_name;
        let (caller, access) = work_queue_caller_of(
            &self.fs,
            sessions_base,
            &req.session_id,
        )?
        .ok_or_else(|| {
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
        record_call(&self.fs, sessions_base, req, &response);
        Ok(response)
    }

    /// `work_item_report` naming a queue another host holds (`#queue-truth` 11/12): reported for the
    /// item the caller's own record links it to, through the routing door — sent to the queue's host
    /// now, kept in the outbox until that host has it — and not forwarded whole, which would lose
    /// the report when that host is down. `None` for any other call.
    async fn report_to_a_queue_on_another_host(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
    ) -> Result<Option<ExecuteToolResponse>, Status> {
        if req.tool_name != tddy_tool_engine_session_tools::work_item_report_tools::WORK_ITEM_REPORT
        {
            return Ok(None);
        }
        let here = tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(
            &self.config,
        );
        if !tddy_tool_engine_session_tools::work_queue_access::names_a_queue_on_another_host(
            &req.args_json,
            &here,
        ) {
            return Ok(None);
        }
        let os_user = self.os_user_of(&req.session_token)?;
        let outcome = self
            .report_through_the_routing_door(req, sessions_base, &os_user)
            .await;
        let response = response_of(match outcome {
            Ok(result) => ToolOutcome::ok(result.to_string()),
            Err(reason) => ToolOutcome::err(format!("{}: {reason}", req.tool_name)),
        });
        record_call(&self.fs, sessions_base, req, &response);
        Ok(Some(response))
    }

    async fn report_through_the_routing_door(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        os_user: &str,
    ) -> Result<serde_json::Value, String> {
        let reports = self
            .project_home_host
            .session_reports
            .get()
            .ok_or_else(|| {
                "this host was given no session reports: nothing is attached to keep them"
                    .to_string()
            })?;
        let named = tddy_tool_engine_session_tools::work_item_report_tools::parse_report_call_args(
            &req.args_json,
        )?;
        let items = tddy_session_lifecycle::queue_state_sync::ChangesetItemResolver::new(
            std::sync::Arc::clone(&self.fs),
            sessions_base,
        );
        report_ops::run_on_another_host(reports, &items, os_user, &req.session_id, named).await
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
        let here = tddy_daemon_kernel_api::api::daemon_identity::local_instance_id_for_config(
            &self.config,
        );
        if !tddy_tool_engine_session_tools::work_queue_access::names_a_queue_on_another_host(
            &req.args_json,
            &here,
        ) {
            return Ok(None);
        }
        let Some(answered) = self.served_on_target_host(req).await? else {
            return Ok(None);
        };
        record_call(&self.fs, sessions_base, req, &answered);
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

pub(crate) mod decision_ops;
mod group_ops;
mod item_file_ops;
mod open_pr_ops;
mod queue_legs;
mod report_ops;

mod pr_sync;

mod group_stack_sync;
mod group_status;
pub(super) mod stack_tools;
#[cfg(test)]
mod tests;
