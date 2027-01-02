//! What the six lifecycle tools need from their host.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tddy_changeset_format::orchestration_mark::OrchestrationMark;
use tddy_worktree_service_rules::session_target::SessionTarget;

use crate::api::project_home::ProjectHomePort;

/// What the tools need from the daemon beyond the target resolver and `terminate_session`: writing
/// a session's mark, deleting a session, and the Worktrees screen's three actions, all on this host.
///
/// Every default refuses, so a port that does none of them need not name them.
#[async_trait]
pub trait ProjectHomeLifecyclePort: ProjectHomePort {
    /// Record `mark` in `target`'s `.session.yaml`, or remove its mark when `mark` is `None`. Only
    /// records: stopping a session marked paused is the tool's, through
    /// [`ProjectHomePort::terminate_session`].
    async fn set_session_mark(
        &self,
        target: &SessionTarget,
        mark: Option<&OrchestrationMark>,
    ) -> Result<(), String> {
        let _ = (target, mark);
        Err(NO_LIFECYCLE.to_string())
    }

    /// Record `display_name` as `target`'s name in its `.session.yaml`, or clear its name when it
    /// is `None` — as the web's rename does (`RenameSession`). The tool has already normalised the
    /// name; a running session is renamed like a stopped one.
    async fn rename_session(
        &self,
        target: &SessionTarget,
        display_name: Option<&str>,
    ) -> Result<(), String> {
        let _ = (target, display_name);
        Err(NO_LIFECYCLE.to_string())
    }

    /// Delete `target` as `DeleteSession` does — record, worktree and all. The tool has already
    /// refused an active target.
    async fn delete_session(&self, target: &SessionTarget) -> Result<(), String> {
        let _ = target;
        Err(NO_LIFECYCLE.to_string())
    }

    /// `CleanWorktree` on the worktree at `path` of `project_id` (`git clean -fdx`).
    async fn clear_worktree(&self, project_id: &str, path: &Path) -> Result<(), String> {
        let _ = (project_id, path);
        Err(NO_LIFECYCLE.to_string())
    }

    /// `RemoveWorktree` on the worktree at `path` of `project_id` (`git worktree remove`; the
    /// branch is kept). An error names why it was not removed — uncommitted changes naming
    /// `CommitSessionWorktree` and `StashSessionWorktree`, among them.
    async fn delete_worktree(&self, project_id: &str, path: &Path) -> Result<(), String> {
        let _ = (project_id, path);
        Err(NO_LIFECYCLE.to_string())
    }

    /// Whether `path` is a home worktree of `project_id` on this host — the legacy shared one, or
    /// any session's own under the project's home area. `DeleteWorktree` refuses it, whoever
    /// calls; no session deletes a checkout a home session runs in.
    async fn is_a_project_home_worktree(
        &self,
        project_id: &str,
        path: &Path,
    ) -> Result<bool, String> {
        let _ = (project_id, path);
        Err(NO_LIFECYCLE.to_string())
    }

    /// `RestoreSessionWorktree` for `target`, whose worktree was deleted: the path it was cut at.
    /// The tool has already refused an active target.
    async fn restore_worktree(&self, target: &SessionTarget) -> Result<PathBuf, String> {
        let _ = target;
        Err(NO_LIFECYCLE.to_string())
    }
}

/// The refusal of a port that does none of the lifecycle actions.
pub const NO_LIFECYCLE: &str = "this host marks, deletes and clears nothing";
