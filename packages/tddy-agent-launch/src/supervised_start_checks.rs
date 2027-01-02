//! Start-time repository checks routed through the session user's supervised [`RemoteShell`]:
//!
//! - Chain-base resolution (`resolve_chain_base_ref_via_shell`): resolves a PR-stack node's
//!   default base or a regular parent session's remote + canonical repository path through the
//!   user's shell rather than running git or canonicalizing user paths inside the daemon.
//! - Primary-checkout reuse and claim resolution (`the_primary_checkout_via_shell`,
//!   `primary_checkout_holder_via_shell`): finds any reused branch worktree via
//!   `git worktree list --porcelain` and canonicalizes paths through the user's shell.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use tddy_git_api::api::{GitPlumbing, HostGit, UserShellGit};
use tddy_git_exec_contract::GitProgram;

use tddy_core::changeset::WorkQueueGraph;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel::live_sessions::LiveSessions;
use tddy_projects::project_storage::{ProjectData, ProjectStore};
use tddy_remote_shell::RemoteShell;
use tddy_session_activity_api::api::session_records::SessionRecords;
use tddy_session_split::service_util;
use tddy_worktree_service_rules::primary_checkout_claim::{SessionClaim, SessionListing};

const NO_BRANCH_CHAIN_MSG: &str = "PRD acceptance copy: parent session must record a branch before chaining (operators: push or persist branch name)";
const NO_REPO_PATH_CHAIN_MSG: &str = "Parent session changeset must record repo_path for repository alignment when chaining (operators: persist the workspace repository path in changeset.yaml)";

/// The session user's shell, and the git that is run through it.
#[derive(Clone, Copy)]
pub struct UserShell<'a> {
    pub git: &'a dyn UserShellGit,
    pub shell: &'a dyn RemoteShell,
}

/// Resolve the integration base ref for a session spawned with an optional `work_queue_parent`,
/// running every git and path probe on `repo_root` through `user`'s shell.
pub async fn resolve_chain_base_ref_via_shell(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    user: UserShell<'_>,
    sessions_base: &Path,
    work_queue_parent: Option<&str>,
    repo_root: &Path,
    work_item_id: &str,
    new_branch_name: &str,
) -> Result<Option<String>, String> {
    let Some(sp) = work_queue_parent else {
        return Ok(None);
    };
    if tddy_core::parent_owns_a_work_queue(fs.clone(), sessions_base, sp) {
        let Some((_, stack, node_id)) = tddy_core::work_item_for_spawn(
            fs.clone(),
            sessions_base,
            sp,
            work_item_id,
            new_branch_name,
        ) else {
            return Ok(None);
        };
        let default_base = user
            .git
            .resolve_default_base_ref_via_shell(user.shell, repo_root)
            .await
            .map_err(|e| format!("could not resolve default branch for pr-stack node: {e}"))?;
        let base = stack
            .base_ref_for_spawn(&node_id, &default_base)
            .map_err(|e| e.to_string())?;
        return Ok(Some(base));
    }
    resolve_parent_session_chain_base_via_shell(&**fs, user, sessions_base, sp, repo_root)
        .await
        .map(Some)
        .map_err(|e| format!("could not resolve stack parent branch: {e}"))
}

async fn resolve_parent_session_chain_base_via_shell(
    fs: &dyn tddy_fs_contract::Fs,
    user: UserShell<'_>,
    sessions_base: &Path,
    parent_session_id: &str,
    child_project_repo: &Path,
) -> Result<String, String> {
    let parent_dir = unified_session_dir_path(sessions_base, parent_session_id);
    if !parent_dir.is_dir() {
        return Err(format!(
            "parent session not found under sessions tree: {}",
            parent_dir.display()
        ));
    }
    let cs = tddy_core::read_changeset_on(fs, &parent_dir).map_err(|e| e.to_string())?;
    let branch_name = cs.branch.clone().or(cs.branch_suggestion.clone());
    let Some(branch_path) = branch_name else {
        return Err(NO_BRANCH_CHAIN_MSG.to_string());
    };
    let Some(parent_repo) = cs.repo_path.as_deref() else {
        return Err(NO_REPO_PATH_CHAIN_MSG.to_string());
    };
    let trimmed = branch_path.trim().trim_start_matches('/');
    if trimmed.is_empty() {
        return Err("parent session branch name is empty".to_string());
    }

    let remote = user
        .git
        .detect_default_remote_name_via_shell(user.shell, child_project_repo)
        .await?
        .unwrap_or_else(|| "origin".to_string());
    let origin_ref = format!("{remote}/{trimmed}");
    tddy_git_api::api::validate_chain_pr_integration_base_ref(&origin_ref)?;

    let parent_path = Path::new(parent_repo);
    let parent_canon = user
        .git
        .canonicalize_dir_via_shell(user.shell, parent_path)
        .await
        .unwrap_or_else(|_| parent_path.to_path_buf());
    let child_canon = user
        .git
        .canonicalize_dir_via_shell(user.shell, child_project_repo)
        .await
        .unwrap_or_else(|_| child_project_repo.to_path_buf());
    if parent_canon != child_canon {
        return Err(format!(
            "parent session repository ({}) does not match selected project repository ({})",
            parent_canon.display(),
            child_canon.display()
        ));
    }
    Ok(origin_ref)
}

/// Resolve the project primary checkout a start would work in, using `user`'s shell for git
/// worktree inspection and path canonicalization instead of touching the checkout in-process.
#[allow(clippy::too_many_arguments)]
pub async fn the_primary_checkout_via_shell(
    projects: &dyn ProjectStore,
    user: UserShell<'_>,
    tddy_data_dir: &Path,
    os_user: &str,
    repo_path: &str,
    intent: &str,
    selected_branch: &str,
    project_id: &str,
    cuts_on_this_host: bool,
) -> Option<PathBuf> {
    if !repo_path.is_empty() {
        return user
            .git
            .canonicalize_dir_via_shell(user.shell, Path::new(repo_path))
            .await
            .ok();
    }
    if intent != "work_on_selected_branch"
        || selected_branch.is_empty()
        || project_id.is_empty()
        || !cuts_on_this_host
    {
        return None;
    }
    let (_, project) = service_util::find_registered_project(
        projects,
        &tddy_daemon_kernel::user_paths::OsUserDirs,
        tddy_data_dir,
        os_user,
        project_id,
    )
    .ok()?;
    let repo_root =
        service_util::project_repo_root_for_user_via_shell(user.git, user.shell, &project)
            .await
            .ok()?;
    let reused = user
        .git
        .find_existing_worktree_for_branch_via_shell(
            user.shell,
            &repo_root,
            tddy_git_api::api::local_branch_name(selected_branch),
        )
        .await
        .ok()??;
    let primary = user
        .git
        .canonicalize_dir_via_shell(user.shell, Path::new(&project.main_repo_path))
        .await
        .ok()?;
    let reused = user
        .git
        .canonicalize_dir_via_shell(user.shell, &reused)
        .await
        .ok()?;
    (reused == primary).then_some(reused)
}

/// Supervised counterpart of `tddy_worktree_service_rules::primary_checkout_claim::primary_checkout_holder`
/// that canonicalizes project and session paths through `user`'s shell.
pub async fn primary_checkout_holder_via_shell(
    user: UserShell<'_>,
    projects: &[ProjectData],
    live_sessions: &LiveSessions,
    listing: &dyn SessionListing,
    path: &Path,
) -> Option<SessionClaim> {
    let mut is_primary = false;
    for project in projects {
        if let Ok(primary) = user
            .git
            .canonicalize_dir_via_shell(user.shell, Path::new(&project.main_repo_path))
            .await
        {
            if primary == path {
                is_primary = true;
                break;
            }
        }
    }
    if !is_primary {
        return None;
    }
    let sessions = listing.sessions().ok()?;
    for session in sessions {
        if session.is_workspace || !live_sessions.contains(&session.session_id) {
            continue;
        }
        let Some(repo_path) = session.repo_path.as_ref() else {
            continue;
        };
        if let Ok(recorded) = user
            .git
            .canonicalize_dir_via_shell(user.shell, repo_path)
            .await
        {
            if recorded == path {
                return Some(session);
            }
        }
    }
    None
}

/// Resolve the held primary checkout and its holder for a start on a supervised host, using
/// `user`'s shell for every git and path probe on the user's repositories.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn find_held_primary_checkout_via_shell(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    user: UserShell<'_>,
    tddy_data_dir: &Path,
    projects_dir: &Path,
    listing: DiskSessionListing,
    os_user: &str,
    repo_path: &str,
    intent: &str,
    selected_branch: &str,
    project_id: &str,
    cuts_on_this_host: bool,
    live: &LiveSessions,
) -> Result<Option<(PathBuf, SessionClaim)>, tddy_rpc::Status> {
    let Some(held) = the_primary_checkout_via_shell(
        &tddy_projects::project_storage::FileProjectStore::new(fs.clone()),
        user,
        tddy_data_dir,
        os_user,
        repo_path,
        intent,
        selected_branch,
        project_id,
        cuts_on_this_host,
    )
    .await
    else {
        return Ok(None);
    };
    let projects = tddy_projects::project_storage::read_projects_on(&**fs, projects_dir)
        .map_err(|e| tddy_rpc::Status::internal(e.to_string()))?;
    Ok(
        primary_checkout_holder_via_shell(user, &projects, live, &listing, &held)
            .await
            .map(|holder| (held, holder)),
    )
}

/// The sessions this daemon serves, as the primary-checkout rule reads them.
pub(crate) struct DiskSessionListing {
    pub(crate) records: std::sync::Arc<dyn SessionRecords>,
    pub(crate) sessions_base: PathBuf,
}

impl SessionListing for DiskSessionListing {
    fn sessions(&self) -> anyhow::Result<Vec<SessionClaim>> {
        Ok(self
            .records
            .sessions_in(&self.sessions_base, &LiveSessions::none())?
            .into_iter()
            .map(|session| SessionClaim {
                session_id: session.session_id,
                name: session.display_name,
                repo_path: (!session.repo_path.is_empty())
                    .then(|| PathBuf::from(session.repo_path)),
                is_workspace: tddy_coding_agent_specs::is_no_agent_session_type(
                    &session.session_type,
                ),
            })
            .collect())
    }
}

/// The project primary checkout an agent session's start would work in (in-process path).
#[allow(clippy::too_many_arguments)]
pub(crate) fn the_primary_checkout_of(
    git: &GitProgram,
    host_git: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    projects: &dyn ProjectStore,
    tddy_data_dir: &Path,
    os_user: &str,
    repo_path: &str,
    intent: &str,
    selected_branch: &str,
    project_id: &str,
    cuts_on_this_host: bool,
) -> Option<PathBuf> {
    if !repo_path.is_empty() {
        return fs.canonicalize(Path::new(repo_path)).ok();
    }
    if intent != "work_on_selected_branch"
        || selected_branch.is_empty()
        || project_id.is_empty()
        || !cuts_on_this_host
    {
        return None;
    }
    let (_, project) = service_util::find_registered_project(
        projects,
        &tddy_daemon_kernel::user_paths::OsUserDirs,
        tddy_data_dir,
        os_user,
        project_id,
    )
    .ok()?;
    let repo_root = service_util::project_repo_root(&project).ok()?;
    let reused = host_git.worktree_path_for_branch(
        git,
        &repo_root,
        tddy_git_api::api::local_branch_name(selected_branch),
    )?;
    let primary = fs.canonicalize(Path::new(&project.main_repo_path)).ok()?;
    let reused = fs.canonicalize(&reused).ok()?;
    (reused == primary).then_some(reused)
}

/// Local chain-base resolution: runs through the user's supervised shell when present, otherwise
/// off the async worker in-process.
pub(crate) async fn resolve_local_chain_base_ref(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    host_git: &Arc<dyn HostGit>,
    lookup: &crate::work_queue_parent::WorkItemBaseLookup<'_>,
) -> Result<Option<String>, tddy_rpc::Status> {
    if let Some(shell) = service_util::supervised_shell_for_user(fs, lookup.os_user) {
        return resolve_chain_base_ref_via_shell(
            fs,
            UserShell {
                git: &**host_git,
                shell: shell.as_ref(),
            },
            lookup.sessions_base,
            lookup.work_queue_parent,
            lookup.repo_root,
            lookup.work_item_id,
            lookup.new_branch_name,
        )
        .await
        .map_err(tddy_rpc::Status::failed_precondition);
    }
    tddy_core::resolve_chain_base_ref_off_worker(
        git.clone(),
        host_git.clone(),
        fs.clone(),
        lookup.sessions_base.to_path_buf(),
        lookup.work_queue_parent.map(str::to_string),
        tddy_session_worktree_api::api::session_worktree_git::SpawnedBranch {
            repo_root: lookup.repo_root,
            work_item_id: lookup.work_item_id,
            new_branch_name: lookup.new_branch_name,
        },
    )
    .await
    .map_err(tddy_rpc::Status::failed_precondition)
}

/// Resolve the branch name recorded for a freshly cut CLI session worktree, detecting the
/// project's effective remote through `os_user`'s supervised shell when present.
#[allow(clippy::too_many_arguments)]
pub(crate) async fn resolved_spawned_branch(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    session_dir: &Path,
    branch_worktree_intent: &str,
    new_branch_name: &str,
    selected_branch_to_work_on: &str,
    project_id: &str,
    projects_dir: &Path,
    repo_root: &Path,
    os_user: &str,
    host_git: &Arc<dyn HostGit>,
) -> Result<String, tddy_rpc::Status> {
    let remote =
        tddy_session_split::as_user_project_git::effective_remote_name_for_project_as_user(
            git,
            fs,
            host_git,
            os_user,
            tddy_session_split::as_user_project_git::RemoteNameQuery {
                projects: &tddy_projects::project_storage::FileProjectStore::new(fs.clone()),
                projects_dir,
                project_id,
                repo_root,
            },
        )
        .await
        .map_err(|e| tddy_rpc::Status::internal(e.to_string()))?;
    Ok(crate::hooks_and_urls::spawned_branch_of_session(
        &**fs,
        session_dir,
        crate::hooks_and_urls::effective_spawn_branch(
            branch_worktree_intent,
            new_branch_name,
            selected_branch_to_work_on,
            &remote,
        ),
    ))
}
