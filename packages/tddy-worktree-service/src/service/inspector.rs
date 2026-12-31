//! The session inspector's Worktree-sync and PR-tab handlers (`#workqueue` 4/14): resolve the session,
//! then hand its worktree to [`crate::worktree_sync`] or its branch to [`crate::pull_request_view`].

use std::path::{Path, PathBuf};
use tddy_changeset_api::api::session_metadata::read_session_metadata_on;
use tddy_changeset_api::api::store::read_changeset_on;
use tddy_git_exec_contract::GitProgram;

use tddy_rpc::{Response, Status};
use tddy_service_interface::proto::worktree::{
    SessionPullRequestView, SessionWorktreeRequest, WorktreeSyncState,
};

use super::WorktreeServiceImpl;
use crate::git_key_gate::settle_the_remote_key;
use crate::pull_request_view::watch_pull_request;
use crate::service_helpers::{blocking_within, sync_state_to_proto};
use crate::stream::MpscResultStream;
use crate::worktree_sync::sync_remote_of;
use tddy_worktree_service_api::api::git_key_gate::KeyAsking;
use tddy_worktree_service_rules::loss::{SyncState, WorktreeSyncError};

impl WorktreeServiceImpl {
    /// Run a sync-state read or action in session `req.session_id`'s own worktree, off the async
    /// runtime and under the request deadline. A target session's worktree lives on another host:
    /// it answers with the reason it is unavailable rather than an error.
    pub(super) async fn session_sync(
        &self,
        op_label: &'static str,
        req: SessionWorktreeRequest,
        action: fn(&GitProgram, &Path) -> Result<SyncState, WorktreeSyncError>,
    ) -> Result<Response<WorktreeSyncState>, Status> {
        let os_user = self.authorize(&req.session_token)?;
        let session_dir = self.session_dir_for(&os_user, req.session_id.trim())?;
        if !session_dir.is_dir() {
            return Err(Status::not_found("session not found"));
        }
        if crate::target_worktrees::target_session_in(self.fs.as_ref(), &session_dir).is_some() {
            // TODO: no target-side sync-state reader yet —
            // docs/dev/todo/2026-11-22-target-session-inspector-has-no-sync-state-or-pr.md
            return Ok(Response::new(WorktreeSyncState {
                unavailable_reason: "a target session's worktree sync state is not available"
                    .to_string(),
                ..Default::default()
            }));
        }
        let worktree = read_session_metadata_on(self.fs.as_ref(), &session_dir)
            .map_err(|e| Status::internal(format!("session metadata: {e}")))?
            .repo_path
            .map(PathBuf::from)
            .ok_or_else(|| Status::failed_precondition("session has no worktree"))?;
        if !worktree.is_dir() {
            return Err(Status::failed_precondition(
                "the session's worktree is not on disk",
            ));
        }
        // The daemon's own git asks the caller for a locked key first (`#key-unlock` 5/7): the
        // sync state's read fetches too, so every op here settles the branch's remote the same
        // way. A worktree whose remote cannot be resolved settles nothing — the action's own
        // answer (a detached HEAD, a missing repository) is the refusal then.
        if let Some(gate) = self.git_key_gate.as_ref() {
            if let Ok(Some(remote)) = sync_remote_of(&self.git, &worktree) {
                let github_user = (self.user_resolver)(&req.session_token)
                    .ok_or_else(|| Status::unauthenticated("invalid or expired session"))?;
                settle_the_remote_key(
                    &self.git,
                    gate.as_ref(),
                    &worktree,
                    &remote,
                    &os_user,
                    KeyAsking::Caller {
                        operator: github_user,
                        session_id: Some(req.session_id.trim().to_string()),
                        operation: sync_operation_of(op_label),
                        wait: tddy_ssh_key_api::api::PromptWait::MidSession,
                    },
                )
                .await
                .map_err(|e| Status::failed_precondition(e.0))?;
            }
        }
        let git = self.git.clone();
        let state = blocking_within(self.request_timeout(), op_label, move || {
            action(&git, &worktree).map_err(|e| anyhow::anyhow!(e.0))
        })
        .await?;
        Ok(Response::new(sync_state_to_proto(state)))
    }

    /// `StreamSessionPullRequest`: the PR view of session `req.session_id`'s branch, live from the
    /// host's GitHub inbox until the client goes away.
    pub(super) async fn session_pull_request_stream(
        &self,
        req: SessionWorktreeRequest,
    ) -> Result<Response<MpscResultStream<SessionPullRequestView>>, Status> {
        let os_user = self.authorize(&req.session_token)?;
        let session_id = req.session_id.trim();
        let session_dir = self.session_dir_for(&os_user, session_id)?;
        if !session_dir.is_dir() {
            return Err(Status::not_found("session not found"));
        }
        let (tx, rx) = tokio::sync::mpsc::unbounded_channel();
        if crate::target_worktrees::target_session_in(self.fs.as_ref(), &session_dir).is_some() {
            // TODO: a target session's branch lives on another host; its PR is not read from here —
            // docs/dev/todo/2026-11-22-target-session-inspector-has-no-sync-state-or-pr.md
            let view = SessionPullRequestView {
                unavailable_reason: "a target session's pull request is not available".to_string(),
                ..Default::default()
            };
            let _ = tx.send(Ok(view));
            return Ok(Response::new(MpscResultStream::from(rx)));
        }
        let pull_requests = self
            .pull_requests
            .get()
            .ok_or_else(|| Status::failed_precondition("this daemon reads no pull requests"))?;
        let metadata = read_session_metadata_on(self.fs.as_ref(), &session_dir)
            .map_err(|e| Status::internal(format!("session metadata: {e}")))?;
        let branch = read_changeset_on(self.fs.as_ref(), &session_dir)
            .map_err(|e| Status::internal(format!("session changeset: {e}")))?
            .branch
            .ok_or_else(|| Status::failed_precondition("the session records no branch"))?;
        let site = pull_requests.site_for_session(
            &os_user,
            session_id,
            &metadata.project_id,
            &req.session_token,
        )?;

        let mut watch = watch_pull_request(site.inbox, site.repo, branch);
        tokio::spawn(async move {
            loop {
                // Ends with the client, not only at its next view: a dropped watch stops the
                // inbox subscription behind it.
                let view = tokio::select! {
                    () = tx.closed() => return,
                    view = watch.next() => view,
                };
                let Some(view) = view else { return };
                if tx.send(Ok(view)).is_err() {
                    return;
                }
            }
        });
        Ok(Response::new(MpscResultStream::from(rx)))
    }
}

/// The key operation a sync op's caller is asked about: the push for `PushWorktree`, a fetch for
/// the pull and the sync-state read — every one of them fetches first (`#key-unlock` 5/7).
fn sync_operation_of(op_label: &str) -> tddy_ssh_key_api::api::KeyOperation {
    if op_label == "PushWorktree" {
        tddy_ssh_key_api::api::KeyOperation::Push
    } else {
        tddy_ssh_key_api::api::KeyOperation::Fetch
    }
}
