//! `SetSessionMark`, `RenameSession`, `DeleteSession`, `ClearWorktree`, `DeleteWorktree` and
//! `RestoreWorktree` answered on this host (`#orchestrators` 5/11): the mark and the name are
//! written to the target's `.session.yaml`, a delete is the web's Delete, and the three worktree actions run the
//! host's worktree operations, the ones the Worktrees screen's RPCs run.

use std::path::{Path, PathBuf};

use async_trait::async_trait;
use tddy_core::orchestration_mark::OrchestrationMark;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_git_contract::home_worktree_path;
use tddy_rpc::Request;
use tddy_service_interface::proto::session::DeleteSessionRequest;
use tddy_tool_engine::project_home_lifecycle_tools::ProjectHomeLifecyclePort;
use tddy_worktree_service_rules::removal::{CleanWorktreeError, RemoveWorktreeError};
use tddy_worktree_service_rules::session_target::SessionTarget;

use crate::exec_tool::project_home::daemon_home::DaemonProjectHome;

#[async_trait]
impl ProjectHomeLifecyclePort for DaemonProjectHome {
    async fn set_session_mark(
        &self,
        target: &SessionTarget,
        mark: Option<&OrchestrationMark>,
    ) -> Result<(), String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &target.session_id);
        let mark = mark.cloned();
        let session_id = target.session_id.clone();
        let fs = std::sync::Arc::clone(&self.fs);
        tokio::task::spawn_blocking(move || {
            let mut metadata = tddy_core::read_session_metadata_on(fs.as_ref(), &session_dir)
                .map_err(|e| format!("cannot read session {session_id}'s record: {e}"))?;
            metadata.orchestration_mark = mark;
            tddy_core::session_metadata::write_session_metadata_on(
                fs.as_ref(),
                &session_dir,
                &metadata,
            )
            .map_err(|e| format!("cannot record session {session_id}'s mark: {e}"))
        })
        .await
        .map_err(|e| format!("recording the mark failed: {e}"))?
    }

    async fn rename_session(
        &self,
        target: &SessionTarget,
        display_name: Option<&str>,
    ) -> Result<(), String> {
        let session_dir = unified_session_dir_path(&self.sessions_base, &target.session_id);
        let display_name = display_name.unwrap_or_default().to_string();
        let session_id = target.session_id.clone();
        let fs = std::sync::Arc::clone(&self.fs);
        tokio::task::spawn_blocking(move || {
            tddy_core::session_display_name::rename_session(
                fs.as_ref(),
                &session_dir,
                &display_name,
            )
            .map(|_| ())
            .map_err(|e| format!("cannot name session {session_id}: {e}"))
        })
        .await
        .map_err(|e| format!("recording the name failed: {e}"))?
    }

    async fn delete_session(&self, target: &SessionTarget) -> Result<(), String> {
        self.launch
            .delete_session_at_session_coordinate(Request::direct(DeleteSessionRequest {
                session_token: self.session_token.clone(),
                session_id: target.session_id.clone(),
            }))
            .await
            .map(|_| ())
            .map_err(|status| format!("cannot delete: {}", status.message()))
    }

    async fn clear_worktree(&self, project_id: &str, path: &Path) -> Result<(), String> {
        // Asked for before anything is read: a host that cannot clean says so and does nothing.
        let worktrees = self.host_worktrees("the clearing of the worktree")?;
        let main_repo = self.main_repo(project_id)?;
        let path = path.to_path_buf();
        let git = std::sync::Arc::clone(&self.launch.git);
        tokio::task::spawn_blocking(move || {
            worktrees
                .clean_worktree_under_repo(&git().map_err(|e| e.to_string())?, &main_repo, &path)
                .map_err(|e| match e {
                    CleanWorktreeError::GitFailed { message } => message,
                    CleanWorktreeError::NotListed => {
                        format!("{} is not a worktree of this project", path.display())
                    }
                    CleanWorktreeError::CannotCleanPrimary => {
                        format!("{} is the project's main checkout", path.display())
                    }
                    CleanWorktreeError::Io(message) => message,
                })
        })
        .await
        .map_err(|e| format!("clearing the worktree failed: {e}"))?
    }

    async fn delete_worktree(&self, project_id: &str, path: &Path) -> Result<(), String> {
        let worktrees = self.host_worktrees("the deletion of the worktree")?;
        let main_repo = self.main_repo(project_id)?;
        let path = path.to_path_buf();
        let git = std::sync::Arc::clone(&self.launch.git);
        tokio::task::spawn_blocking(move || {
            if worktree_is_dirty(&git, &path) {
                return Err(format!(
                    "worktree {} has uncommitted changes: commit them with CommitSessionWorktree or set them aside with StashSessionWorktree first",
                    path.display()
                ));
            }
            worktrees.remove_worktree_under_repo(&git().map_err(|e| e.to_string())?, &main_repo, &path).map_err(|e| match e {
                RemoveWorktreeError::GitFailed { message } => {
                    if message.contains("modified or untracked")
                        || message.contains("contains modified")
                    {
                        format!(
                            "worktree {} has uncommitted changes: commit them with CommitSessionWorktree or set them aside with StashSessionWorktree first",
                            path.display()
                        )
                    } else {
                        message
                    }
                }
                RemoveWorktreeError::NotListed => {
                    format!("{} is not a worktree of this project", path.display())
                }
                RemoveWorktreeError::CannotRemovePrimary => {
                    format!("{} is the project's main checkout", path.display())
                }
                RemoveWorktreeError::Io(message) => message,
            })
        })
        .await
        .map_err(|e| format!("deleting the worktree failed: {e}"))?
    }

    /// Whether `path` is a home worktree of `project_id` on this host: the legacy shared one, or
    /// any session's own under the project's home area — each spelled as the list spells it, or
    /// through a symlink.
    async fn is_a_project_home_worktree(
        &self,
        project_id: &str,
        path: &Path,
    ) -> Result<bool, String> {
        let main_repo = self.main_repo(project_id)?;
        let worktrees_root = tddy_git_api::api::worktree_dir(&main_repo);
        let shared = home_worktree_path(&worktrees_root, project_id);
        let homes = tddy_git_contract::session_home_worktrees_root(&worktrees_root, project_id);
        let same = |candidate: &Path| {
            path == candidate
                || self
                    .fs
                    .canonicalize(path)
                    .ok()
                    .is_some_and(|resolved| resolved == candidate)
        };
        let under_homes = path.starts_with(&homes)
            || self
                .fs
                .canonicalize(path)
                .map(|resolved| resolved.starts_with(&homes))
                .unwrap_or(false);
        Ok(same(&shared) || under_homes)
    }

    async fn restore_worktree(&self, target: &SessionTarget) -> Result<PathBuf, String> {
        let main_repo = self.main_repo(&target.project_id)?;
        let session_dir = unified_session_dir_path(&self.sessions_base, &target.session_id);
        // The fetch a restore may need runs through this user's settled agent, the way a
        // session start's does: the daemon's own environment carries none under a supervisor.
        // Resolved inside the blocking closure: looking for the agent probes sockets, and a
        // slow one must not park a runtime worker.
        let os_user = self.os_user.clone();
        let fs = std::sync::Arc::clone(&self.fs);
        let git = std::sync::Arc::clone(&self.launch.git);
        let plumbing = crate::installed_host_git(&self.launch.host_git)
            .map_err(|status| status.message().to_string())?;
        tokio::task::spawn_blocking(move || {
            use tddy_host_service::ssh_agent::AgentSocketResolver as _;
            let ssh_env = match tddy_host_service::ssh_agent::WellKnownAgentSockets::new(
                std::sync::Arc::clone(&fs),
            )
            .socket_for(&os_user)
            {
                Ok(Some(socket)) => tddy_git_api::api::GitRemoteSshEnv::with_agent_socket(socket),
                Ok(None) => tddy_git_api::api::GitRemoteSshEnv::ambient(),
                // A restore does not necessarily fetch over ssh at all, so a lookup that could
                // not be made falls back to the ambient environment rather than refusing it.
                Err(reason) => {
                    log::warn!(
                        "restore_worktree: could not look for {os_user}'s ssh-agent \
                         ({reason}); fetching with the ambient environment"
                    );
                    tddy_git_api::api::GitRemoteSshEnv::ambient()
                }
            };
            let git = git().map_err(|e| e.to_string())?;
            tddy_core::resolve_persisted_worktree_integration_base_for_session_with_ssh_env(
                &git,
                &*plumbing,
                fs.as_ref(),
                &session_dir,
                &main_repo,
                &ssh_env,
            )
            .and_then(|base_ref| {
                tddy_core::setup_worktree_for_session_with_integration_base_and_ssh_env(
                    &git,
                    &*plumbing,
                    fs.as_ref(),
                    &main_repo,
                    &session_dir,
                    &base_ref,
                    &ssh_env,
                )
            })
        })
        .await
        .map_err(|e| format!("restoring the worktree failed: {e}"))?
    }
}

impl DaemonProjectHome {
    fn main_repo(&self, project_id: &str) -> Result<PathBuf, String> {
        self.host_worktrees("the lookup of the project's main checkout")?
            .project_main_repo_on_host(
                &tddy_projects::project_storage::FileProjectStore::new(self.fs.clone()),
                &tddy_daemon_kernel::user_paths::OsUserDirs,
                &self.tddy_data_dir,
                &self.os_user,
                &self.daemon_instance_id,
                project_id,
            )
            .map_err(|status| status.message().to_string())
    }
}

/// Whether `path` holds uncommitted changes (tracked or untracked), as `git status` reports them.
fn worktree_is_dirty(git: &tddy_git_exec_contract::GitResolver, path: &Path) -> bool {
    git()
        .and_then(|git| {
            git.command()
                .current_dir(path)
                .args(["status", "--porcelain"])
                .output()
        })
        .map(|out| out.status.success() && !out.stdout.is_empty())
        .unwrap_or(false)
}
