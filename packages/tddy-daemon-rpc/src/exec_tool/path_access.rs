//! `RequestPathAccess` answered on this host (`#orchestra` 6/9).
//!
//! Routed from `run_locally` ahead of the local runner, to an orchestrator role alone. Paths the
//! session can already use at the asked mode — in its read reach (`orchestrator_reach`), or inside
//! a write grant it holds — are answered at once without asking. The rest are recorded in the host's [`PathAccessRequests`] — the store the activity service lists from and
//! answers into — announced as a `path_access` pending-question notification, and waited on for
//! [`PATH_ACCESS_WAIT`]. Allowing writes the session's grants (the store does that), so the call
//! returns once the paths are in reach.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_format::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel_api::api::session_notification::QuestionNotice;
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_rpc::Status;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity_api::api::path_access::PathAccess;
use tddy_session_activity_api::api::session_labels::SessionLabels;
use tddy_session_activity_rules::path_access::{
    PathAccessOutcome, PendingPathAccess, PATH_ACCESS_QUESTION_KIND, PATH_ACCESS_WAIT,
};
use tddy_session_activity_rules::path_grants::{mode_name, PathGrantMode};
use tddy_tool_engine_api::api::reach::{SessionReach, SessionReaches};
use tddy_tool_engine_session_tools::path_access_tools::REQUEST_PATH_ACCESS_TOOL;
use tddy_tool_engine_session_tools::path_access_tools::{
    execute_path_access_tool, PathAccessAnswer, PathAccessPort, RequestPathAccessArgs,
    RequestedAccess,
};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::session_target::HomeCaller;

use super::orchestrator_reach::granted_write_path;
use super::project_home::caller::orchestrator_caller;
use super::project_home::caller::record_call;
use super::ExecToolRpcHandler;
use crate::work_queue::activity::SessionPublisher;

/// [`PathAccessPort`] over this host: the caller's reach, the request store and the notification
/// bus.
pub(super) struct DaemonPathAccess {
    os_user: String,
    sessions_base: PathBuf,
    /// The caller's read reach, built for this call.
    reach: Arc<dyn SessionReach>,
    /// Builds the reach a write grant is judged by.
    reaches: Arc<dyn SessionReaches>,
    /// The git-gated reads of the other worktrees in `reach`.
    files: Option<Arc<dyn WorktreeFiles>>,
    requests: Arc<dyn PathAccess>,
    bus: Option<SessionPublisher>,
    /// Names the session the way every other surface does.
    labels: Arc<dyn SessionLabels>,
}

/// Withdraws a request when the call waiting on it is dropped (its caller went away), so a dead
/// request does not stay in the operator's list.
struct Withdraw<'a> {
    requests: &'a dyn PathAccess,
    request_id: &'a str,
}

impl Drop for Withdraw<'_> {
    fn drop(&mut self) {
        self.requests.withdraw(self.request_id);
    }
}

fn grant_mode(access: RequestedAccess) -> PathGrantMode {
    match access {
        RequestedAccess::Read => PathGrantMode::Read,
        RequestedAccess::Write => PathGrantMode::Write,
    }
}

/// Whether `path` is readable through `reach`: inside it, and listed by git where a worktree hides
/// what git does not list.
fn readable(reach: &dyn SessionReach, files: Option<&dyn WorktreeFiles>, path: &str) -> bool {
    reach
        .resolve(path)
        .and_then(|resolved| reach.check_listed(files, &resolved))
        .is_ok()
}

impl DaemonPathAccess {
    /// Tell the operator about `pending` on the bus, as a `path_access` pending question.
    async fn announce(&self, bus: &SessionPublisher, pending: &PendingPathAccess) {
        let label = self
            .labels
            .label_for(&self.sessions_base, &pending.session_id);
        let paths: Vec<String> = pending
            .paths
            .iter()
            .map(|p| p.display().to_string())
            .collect();
        let summary = format!(
            "{} access to {}: {}",
            mode_name(pending.mode),
            paths.join(", "),
            pending.reason
        );
        bus.publish(SessionNotification {
            session_id: pending.session_id.clone(),
            os_user: self.os_user.clone(),
            label: label.clone(),
            kind: SessionNotificationKind::AttentionRequired,
            source: SessionNotificationSource::PendingQuestion,
            text: format!("🔔 Session {label} asks for {summary}"),
            agent: None,
            question: Some(QuestionNotice {
                request_id: pending.request_id.clone(),
                kind: PATH_ACCESS_QUESTION_KIND.to_string(),
                tool_name: REQUEST_PATH_ACCESS_TOOL.to_string(),
                summary,
                questions: Vec::new(),
            }),
            ended: None,
            activity_status: None,
            message: None,
            activity: None,
            at_unix_ms: pending.requested_at_unix_ms,
            captured: None,
            passphrase: None,
        })
        .await;
    }
}

#[async_trait]
impl PathAccessPort for DaemonPathAccess {
    async fn paths_outside_reach(
        &self,
        caller: &HomeCaller,
        paths: &[String],
        mode: RequestedAccess,
    ) -> Result<Vec<String>, String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &caller.session_id);
        let reach = Arc::clone(&self.reach);
        let reaches = Arc::clone(&self.reaches);
        let files = self.files.clone();
        let requests = Arc::clone(&self.requests);
        let paths = paths.to_vec();
        // Reading a grant store and asking git what a worktree lists both block.
        tokio::task::spawn_blocking(move || {
            paths
                .into_iter()
                .filter(|path| match mode {
                    RequestedAccess::Read => !readable(reach.as_ref(), files.as_deref(), path),
                    RequestedAccess::Write => {
                        granted_write_path(reaches.as_ref(), requests.as_ref(), &session_dir, path)
                            .is_none()
                    }
                })
                .collect()
        })
        .await
        .map_err(|e| format!("checking the session's reach failed: {e}"))
    }

    async fn request_path_access(
        &self,
        caller: &HomeCaller,
        args: RequestPathAccessArgs,
    ) -> Result<PathAccessAnswer, String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &caller.session_id);
        let pending = self.requests.request(
            &session_dir,
            &caller.session_id,
            args.paths.iter().map(PathBuf::from).collect(),
            grant_mode(args.mode),
            args.reason,
        )?;
        let _withdraw = Withdraw {
            requests: self.requests.as_ref(),
            request_id: &pending.request_id,
        };

        match &self.bus {
            Some(bus) => self.announce(bus, &pending).await,
            None => log::warn!(
                "this host has no session notification bus: the operator is not told that session {} asks for paths",
                pending.session_id
            ),
        }

        Ok(
            match self
                .requests
                .wait(&pending.request_id, PATH_ACCESS_WAIT)
                .await
            {
                PathAccessOutcome::Allowed => PathAccessAnswer::Allowed,
                PathAccessOutcome::Denied => PathAccessAnswer::Denied,
                PathAccessOutcome::TimedOut => PathAccessAnswer::Unanswered,
            },
        )
    }
}

impl ExecToolRpcHandler {
    /// The [`PathAccessPort`] over this host for `req`'s orchestrator caller, whose home worktree is
    /// `worktree_root`, with its read reach built now.
    pub(super) async fn path_access_port(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
    ) -> Result<DaemonPathAccess, Status> {
        let session_dir = unified_session_dir_path(sessions_base, &req.session_id);
        Ok(DaemonPathAccess {
            os_user: self.os_user_of(&req.session_token)?,
            sessions_base: sessions_base.to_path_buf(),
            reach: self
                .orchestrator_read_reach(&req.session_token, session_dir, worktree_root)
                .await?,
            reaches: Arc::clone(
                &self
                    .session_tools_to("read in an orchestrator's reach")?
                    .reaches,
            ),
            files: self.reach_files(),
            requests: Arc::clone(&self.project_home_host.path_access),
            bus: self.project_home_host.notification_bus.clone(),
            labels: Arc::clone(&self.project_home_host.labels),
        })
    }

    /// Serve `req`'s `RequestPathAccess` for an orchestrator caller whose home worktree is
    /// `worktree_root`, and record the call.
    pub(super) async fn run_path_access_tool(
        &self,
        req: &ExecuteToolRequest,
        sessions_base: &Path,
        worktree_root: &Path,
    ) -> Result<ExecuteToolResponse, Status> {
        let caller = orchestrator_caller(&self.fs, sessions_base, &req.session_id, &req.tool_name)?;
        let port = self
            .path_access_port(req, sessions_base, worktree_root)
            .await?;
        let outcome = execute_path_access_tool(&port, &caller, &req.args_json).await;
        let response = ExecuteToolResponse {
            result_json: outcome.result_json,
            is_error: outcome.is_error,
            error_message: outcome.error_message,
            job_id: outcome.job_id,
            job_running: outcome.job_running,
        };
        record_call(&self.fs, sessions_base, req, &response);
        Ok(response)
    }
}
