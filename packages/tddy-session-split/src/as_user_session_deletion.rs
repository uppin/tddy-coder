//! Session deletion and cancelled-start worktree cleanup routed through the session user's
//! supervised [`RemoteShell`] (`OsUserShell`) so git and `rm -rf` run as the user who owns the
//! checkout, while the daemon removes its own session directory in-process.

use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

use tddy_coding_agent_specs::{CodingAgentRegistry, CodingAgents};
use tddy_core::read_session_metadata_on;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_projects_api::api::ProjectStore;
use tddy_remote_shell_api::api::RemoteShell;
use tddy_rpc::Status;
use tddy_session_activity::session_deletion::{
    self, is_daemon_managed_worktree, records_its_own_worktree, worktree_removal_applies_to,
};
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_api::api::session_worktree_removal::{
    SessionWorktreeRemoval, WorktreeRemovalOutcome,
};
use tddy_worktree_service_rules::removal::no_worktree_operations;

use crate::service_util::supervised_shell_for_user;

/// Remove the session's owned worktree through `shell`, delete the daemon-owned session directory,
/// and prune any registration of a checkout that lived inside the session directory through `shell`.
pub async fn delete_session_directory_via_shell(
    fs: &dyn tddy_fs_contract::Fs,
    shell: &dyn RemoteShell,
    removal: Option<&dyn SessionWorktreeRemoval>,
    sessions_base: &Path,
    session_id: &str,
    projects: Option<(&dyn ProjectStore, &Path)>,
    agents: Option<&CodingAgentRegistry>,
) -> Result<(), Status> {
    let session_id = session_id.trim();
    let session_dir = unified_session_dir_path(sessions_base, session_id);
    if !session_dir.is_dir() {
        return Err(Status::failed_precondition(
            "session is not present on this daemon; use the daemon that owns it (check routing / host)",
        ));
    }

    let metadata = read_session_metadata_on(fs, &session_dir).ok();
    let session_worktree = metadata
        .as_ref()
        .filter(|m| {
            m.target.is_none()
                && worktree_removal_applies_to(
                    agents.map(|agents| agents as &dyn CodingAgents),
                    m.session_type.as_deref().unwrap_or_default(),
                )
        })
        .and_then(|m| m.repo_path.clone())
        .filter(|worktree| records_its_own_worktree(fs, &session_dir, Path::new(worktree)));

    let repo_root = projects
        .zip(metadata.as_ref().map(|m| m.project_id.as_str()))
        .and_then(|((store, pd), pid)| store.find_project(pd, pid).ok().flatten())
        .map(|project| project.main_repo_path);

    let in_session_dir_worktree = session_worktree
        .as_deref()
        .map(PathBuf::from)
        .filter(|w| w.starts_with(&session_dir));

    // A session with a worktree of its own is not deleted by a host that cannot remove it: refused
    // before anything goes, the session directory included.
    let removal = match (session_worktree.as_deref(), removal) {
        (None, removal) => removal,
        (Some(_), Some(removal)) => Some(removal),
        (Some(worktree), None) => {
            return Err(no_worktree_operations(&format!(
                "the delete of session {session_id}, whose worktree {worktree} would be left behind,"
            )));
        }
    };

    if let (Some(worktree_str), Some(removal)) = (session_worktree.as_deref(), removal) {
        if in_session_dir_worktree.is_none() {
            let allow_rm_fallback = is_daemon_managed_worktree(Path::new(worktree_str));
            match removal
                .remove_session_worktree(
                    shell,
                    repo_root.as_deref(),
                    worktree_str,
                    allow_rm_fallback,
                )
                .await
            {
                Ok(WorktreeRemovalOutcome::RemovedByGit) => log::info!(
                    "delete_session_directory_as_user: git worktree remove {:?} for {}",
                    worktree_str,
                    session_id
                ),
                Ok(WorktreeRemovalOutcome::RemovedByFallback) => log::info!(
                    "delete_session_directory_as_user: removed session worktree {:?} for {} (rm -rf fallback)",
                    worktree_str,
                    session_id
                ),
                Ok(WorktreeRemovalOutcome::AlreadyGone) => log::debug!(
                    "delete_session_directory_as_user: worktree {:?} for {} already gone",
                    worktree_str,
                    session_id
                ),
                Ok(WorktreeRemovalOutcome::LeftIntact) => log::info!(
                    "delete_session_directory_as_user: leaving worktree {:?} for {} intact (not a daemon-managed worktree)",
                    worktree_str,
                    session_id
                ),
                Err(e) => log::warn!(
                    "delete_session_directory_as_user: failed to remove worktree {:?} for {}: {e}",
                    worktree_str,
                    session_id
                ),
            }
        }
    }

    session_deletion::delete_session_directory_keeping_worktree(fs, sessions_base, session_id)?;

    if in_session_dir_worktree.is_some() {
        if let (Some(repo), Some(removal)) = (repo_root.as_deref(), removal) {
            if let Err(e) = removal.prune_worktree_registration(shell, repo).await {
                log::warn!(
                    "delete_session_directory_as_user: git worktree prune in {} for {} failed: {e}",
                    repo,
                    session_id
                );
            }
        }
    }
    Ok(())
}

/// What a deletion as another user acts with.
pub struct AsUserDeletion<'a> {
    /// The git the in-process path removes the worktree with.
    pub git: &'a GitProgram,
    pub fs: &'a std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// What removes the worktree, on this host or through the user's shell. A session with a
    /// worktree of its own is refused without it.
    pub worktrees: Option<&'a dyn HostWorktrees>,
}

/// Delete a session directory and its owned worktree as `os_user`: routes worktree git/rm through
/// `OsUserShell` on a supervised cross-user host, keeping the in-process path otherwise.
pub async fn delete_session_directory_as_user(
    with: AsUserDeletion<'_>,
    os_user: &str,
    sessions_base: &Path,
    session_id: &str,
    projects: Option<(&dyn ProjectStore, &Path)>,
    agents: Option<&CodingAgentRegistry>,
) -> Result<(), Status> {
    let AsUserDeletion { git, fs, worktrees } = with;
    match supervised_shell_for_user(fs, os_user) {
        Some(shell) => {
            delete_session_directory_via_shell(
                &**fs,
                shell.as_ref(),
                worktrees.map(|worktrees| worktrees as &dyn SessionWorktreeRemoval),
                sessions_base,
                session_id,
                projects,
                agents,
            )
            .await
        }
        None => session_deletion::delete_session_directory_on(
            git,
            &**fs,
            sessions_base,
            session_id,
            projects,
            agents.map(|agents| agents as &dyn CodingAgents),
            worktrees,
        ),
    }
}
