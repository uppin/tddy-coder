//! Project-level git queries (`ListProjectBranches`, default-remote detection) routed through the
//! session user's supervised shell (`OsUserShell`) when the daemon runs under a separate service
//! account.
//!
//! Kept in its own module so `service_util.rs` stays unchanged and every caller (`tddy-daemon-rpc`,
//! `tddy-agent-launch`) shares one implementation.

use std::path::{Path, PathBuf};
use std::time::Duration;
use tddy_git_exec_contract::GitProgram;

use tddy_projects::project_storage::{self, ProjectData};
use tddy_remote_shell_api::api::RemoteShell;
use tddy_rpc::Status;

use crate::service_util::{
    await_supervised_with_timeout, project_repo_root_for_user_via_shell,
    spawn_blocking_with_timeout, supervised_shell_for_user,
};

/// Resolve the effective remote name for a registered project through `shell` (never running git
/// in-process as the daemon user).
///
/// Resolution order matches [`project_storage::effective_remote_name_for_project`]:
/// 1. Main worktree upstream (`git rev-parse --abbrev-ref @{upstream}`) through `shell`.
/// 2. Project config [`ProjectData::remote_name`].
/// 3. `"origin"` last resort.
pub async fn effective_remote_name_for_project_via_shell(
    fs: &dyn tddy_fs_contract::Fs,
    shell: &dyn RemoteShell,
    projects_dir: &Path,
    project_id: &str,
    repo_root: &Path,
) -> anyhow::Result<String> {
    if let Some(detected) =
        tddy_git::as_user_branches::detect_default_remote_name_via_shell(shell, repo_root)
            .await
            .map_err(|e| anyhow::anyhow!(e))?
    {
        return Ok(detected);
    }
    let project = project_storage::find_project_on(fs, projects_dir, project_id)?
        .ok_or_else(|| anyhow::anyhow!("unknown project: {}", project_id))?;
    if let Some(configured) = project
        .remote_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        return Ok(configured.to_string());
    }
    Ok("origin".to_string())
}

/// Resolve the effective remote name for `project_id` as `os_user`: uses `OsUserShell` on a
/// supervised cross-user host, otherwise [`project_storage::effective_remote_name_for_project`].
pub async fn effective_remote_name_for_project_as_user(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    projects_dir: &Path,
    project_id: &str,
    repo_root: &Path,
    os_user: &str,
) -> anyhow::Result<String> {
    match supervised_shell_for_user(fs, os_user) {
        Some(shell) => {
            effective_remote_name_for_project_via_shell(
                &**fs,
                &shell,
                projects_dir,
                project_id,
                repo_root,
            )
            .await
        }
        None => project_storage::effective_remote_name_for_project(
            git,
            &**fs,
            projects_dir,
            project_id,
            repo_root,
        ),
    }
}

/// Check repository existence, resolve the default remote, and list recent remote branches for
/// `project` through `shell`.
pub async fn list_project_branches_via_shell(
    fs: &dyn tddy_fs_contract::Fs,
    shell: &dyn RemoteShell,
    projects_dir: &Path,
    project: &ProjectData,
    limit: usize,
) -> Result<(Vec<String>, String), Status> {
    let repo_root = project_repo_root_for_user_via_shell(shell, project).await?;
    let remote = effective_remote_name_for_project_via_shell(
        fs,
        shell,
        projects_dir,
        &project.project_id,
        &repo_root,
    )
    .await
    .map_err(|e| Status::internal(e.to_string()))?;
    let branches = tddy_git::as_user_branches::list_recent_remote_branches_via_shell(
        shell, &repo_root, &remote, limit,
    )
    .await
    .map_err(|e| Status::internal(format!("list_recent_remote_branches failed: {e}")))?;
    Ok((branches, remote))
}

/// List recent remote branches for `project` as `os_user`, returning `(branches, default_remote)`.
///
/// Uses `OsUserShell` under [`await_supervised_with_timeout`] on a supervised cross-user host;
/// keeps the in-process blocking path otherwise.
pub async fn list_project_branches_as_user(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    os_user: &str,
    timeout: Duration,
    projects_dir: &Path,
    project: &ProjectData,
    limit: usize,
) -> Result<(Vec<String>, String), Status> {
    if let Some(shell) = supervised_shell_for_user(fs, os_user) {
        return match tokio::time::timeout(
            timeout,
            list_project_branches_via_shell(&**fs, &shell, projects_dir, project, limit),
        )
        .await
        {
            Ok(result) => result,
            Err(_) => {
                // Delegate the timeout formatting to the shared supervised timeout message.
                await_supervised_with_timeout::<(Vec<String>, String)>(
                    Duration::ZERO,
                    "ListProjectBranches: git remote refs",
                    std::future::pending(),
                )
                .await
            }
        };
    }

    let repo_root = PathBuf::from(&project.main_repo_path);
    if !repo_root.exists() {
        return Err(Status::invalid_argument(
            "project main repo path does not exist",
        ));
    }
    let remote = project_storage::effective_remote_name_for_project(
        git,
        &**fs,
        projects_dir,
        &project.project_id,
        &repo_root,
    )
    .map_err(|e| Status::internal(e.to_string()))?;
    let remote_for_closure = remote.clone();
    let git = git.clone();
    let branches =
        spawn_blocking_with_timeout(timeout, "ListProjectBranches: git remote refs", move || {
            tddy_core::list_recent_remote_branches(&git, &repo_root, &remote_for_closure, limit)
                .map_err(|e| anyhow::anyhow!("list_recent_remote_branches failed: {}", e))
        })
        .await?;
    Ok((branches, remote))
}
