//! In-process worktree removal and `git worktree prune` during session deletion.
//!
//! Extracted from `session_deletion.rs` so `session_deletion.rs` stays under the 500-line budget
//! and so the fallback `remove_dir_all` checks its result honestly instead of logging success on
//! failure.

use std::path::{Path, PathBuf};
use tddy_git_exec_contract::GitProgram;

use tddy_projects_api::api::ProjectStore;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;

use super::is_daemon_managed_worktree;

/// Outcome of the `remove_dir_all` fallback for a daemon-managed worktree.
#[derive(Debug, Clone, PartialEq, Eq)]
pub(crate) enum FallbackRemovalOutcome {
    /// Directory was removed by `remove_dir_all`.
    Removed,
    /// Directory was already absent (`ErrorKind::NotFound`).
    AlreadyGone,
    /// `remove_dir_all` failed; the error message is logged and removal is not claimed.
    Failed(String),
}

/// Remove `worktree` via `fs.remove_dir_all` and report the real outcome (never discarding an
/// error and claiming removal).
pub(crate) fn remove_managed_worktree_dir(
    fs: &dyn tddy_fs_contract::Fs,
    worktree: &Path,
    session_id: &str,
) -> FallbackRemovalOutcome {
    match fs.remove_dir_all(worktree) {
        Ok(()) => {
            log::info!(
                "delete_session_directory: removed session worktree {:?} for {} (remove_dir_all fallback)",
                worktree,
                session_id
            );
            FallbackRemovalOutcome::Removed
        }
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => {
            log::debug!(
                "delete_session_directory: session worktree {:?} for {} already gone",
                worktree,
                session_id
            );
            FallbackRemovalOutcome::AlreadyGone
        }
        Err(e) => {
            log::warn!(
                "delete_session_directory: remove_dir_all failed for worktree {:?} of {}: {e}",
                worktree,
                session_id
            );
            FallbackRemovalOutcome::Failed(e.to_string())
        }
    }
}

pub(super) fn remove_session_worktree(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    worktrees: &dyn HostWorktrees,
    projects: Option<(&dyn ProjectStore, &Path)>,
    session_id: &str,
    metadata: &Option<tddy_changeset_api::api::session_metadata::SessionMetadata>,
    session_worktree: &Option<String>,
) {
    if let Some(ref worktree_str) = *session_worktree {
        let worktree = PathBuf::from(worktree_str);
        // Attempt git-aware removal when we have a projects_dir and a project_id.
        let removed_git_aware = if let (Some((store, pd)), Some(ref project_id)) =
            (projects, metadata.as_ref().map(|m| m.project_id.as_str()))
        {
            match store.find_project(pd, project_id) {
                Ok(Some(ref project)) => {
                    let repo_root = PathBuf::from(&project.main_repo_path);
                    match worktrees.remove_worktree_under_repo(git, &repo_root, &worktree) {
                        Ok(()) => {
                            log::info!(
                                "delete_session_directory: git worktree remove {:?} for {}",
                                worktree,
                                session_id
                            );
                            true
                        }
                        Err(e) => {
                            log::warn!(
                                "delete_session_directory: git worktree remove failed for {:?} ({:?}); falling back to remove_dir_all",
                                worktree,
                                e
                            );
                            false
                        }
                    }
                }
                Ok(None) => {
                    log::warn!(
                        "delete_session_directory: project {} not found; falling back to remove_dir_all for {:?}",
                        project_id,
                        worktree
                    );
                    false
                }
                Err(e) => {
                    log::warn!(
                        "delete_session_directory: find_project error ({}); falling back to remove_dir_all for {:?}",
                        e,
                        worktree
                    );
                    false
                }
            }
        } else {
            false
        };

        if !removed_git_aware {
            if is_daemon_managed_worktree(&worktree) {
                match remove_managed_worktree_dir(fs, &worktree, session_id) {
                    FallbackRemovalOutcome::Removed | FallbackRemovalOutcome::AlreadyGone => {
                        worktrees.release_bazel_cache_on_this_host(&worktree);
                        prune_worktree_registration(
                            git,
                            projects,
                            metadata.as_ref(),
                            &worktree,
                            session_id,
                        );
                    }
                    FallbackRemovalOutcome::Failed(_) => {
                        // Do not prune or log success while the checkout directory is still there.
                    }
                }
            } else {
                log::info!(
                    "delete_session_directory: leaving worktree {:?} for {} intact (not a daemon-managed worktree — e.g. a client-supplied repo_path checkout)",
                    worktree,
                    session_id
                );
            }
        }
    }
}

/// Drop the project repository's registration of a checkout that no longer exists.
pub(super) fn prune_worktree_registration(
    git: &GitProgram,
    projects: Option<(&dyn ProjectStore, &Path)>,
    metadata: Option<&tddy_changeset_api::api::session_metadata::SessionMetadata>,
    worktree: &Path,
    session_id: &str,
) {
    let (Some((store, projects_dir)), Some(project_id)) =
        (projects, metadata.map(|m| m.project_id.as_str()))
    else {
        return;
    };
    let Ok(Some(project)) = store.find_project(projects_dir, project_id) else {
        return;
    };
    match git
        .command()
        .current_dir(&project.main_repo_path)
        .args(["worktree", "prune"])
        .output()
    {
        Ok(out) if out.status.success() => log::info!(
            "delete_session_directory: pruned the registration of {:?} for {}",
            worktree,
            session_id
        ),
        Ok(out) => log::warn!(
            "delete_session_directory: `git worktree prune` in {} left {:?} registered for {}: {}",
            project.main_repo_path,
            worktree,
            session_id,
            String::from_utf8_lossy(&out.stderr).trim_end()
        ),
        Err(e) => log::warn!(
            "delete_session_directory: could not run `git worktree prune` in {} for {}: {e}",
            project.main_repo_path,
            session_id
        ),
    }
}
