use crate::runtime::mount::Hosted;
use crate::runtime::mount::Shared;
use crate::runtime::*;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_session_lifecycle::remote_git_service::ProjectsDirResolver;

pub(super) fn bsp_session_resolver(
    user_resolver: &SessionUserResolver,
    config: &DaemonConfig,
    sessions_base_resolver: &SessionsBaseResolver,
) -> tddy_bsp::bsp_service::SessionPathsResolver {
    let user_resolver = user_resolver.clone();
    let config = config.clone();
    let sessions_base_resolver = sessions_base_resolver.clone();
    Arc::new(move |token: &str, session_id: &str| {
        let github_user = (user_resolver)(token)
            .ok_or_else(|| tddy_rpc::Status::unauthenticated("invalid or expired session"))?;
        let os_user = config
            .os_user_for_github(&github_user)
            .ok_or_else(|| tddy_rpc::Status::permission_denied("user not mapped to OS user"))?
            .to_string();
        tddy_core::session_lifecycle::validate_session_id_segment(session_id)
            .map_err(|e| tddy_rpc::Status::invalid_argument(e.message()))?;
        let sessions_base = (sessions_base_resolver)(&os_user)
            .ok_or_else(|| tddy_rpc::Status::internal("could not resolve sessions path"))?;
        let repo_root =
            tddy_session_lifecycle::workspace_session::resolve_worktree_root_for_session(
                &tddy_fs::DiskFs,
                &sessions_base,
                session_id,
            )?;
        let session_dir =
            tddy_core::session_lifecycle::unified_session_dir_path(&sessions_base, session_id);
        Ok((session_dir, repo_root))
    })
}

pub(super) fn chat_workspace_roots(
    user_resolver: &SessionUserResolver,
    config: &DaemonConfig,
    sessions_base_resolver: &SessionsBaseResolver,
    projects_dir_resolver: &ProjectsDirResolver,
) -> tddy_model_registry::ChatWorkspaceRoots {
    let user_resolver = user_resolver.clone();
    let config = config.clone();
    let sessions_base_resolver = sessions_base_resolver.clone();
    let projects_dir_resolver = projects_dir_resolver.clone();
    Arc::new(move |token: &str| {
        operator_workspace_roots(
            &config,
            &user_resolver,
            &sessions_base_resolver,
            &projects_dir_resolver,
            token,
        )
    })
}

/// Where a model chat may run an assistant's tools, for the operator holding `token`.
fn operator_workspace_roots(
    config: &DaemonConfig,
    user_resolver: &SessionUserResolver,
    sessions_base_resolver: &SessionsBaseResolver,
    projects_dir_resolver: &ProjectsDirResolver,
    token: &str,
) -> Result<Vec<PathBuf>, tddy_model_registry::ModelRegistryError> {
    use tddy_model_registry::ModelRegistryError;
    let github_user = (user_resolver)(token).ok_or_else(|| {
        ModelRegistryError::PermissionDenied("invalid or expired session token".to_string())
    })?;
    let os_user = config
        .os_user_for_github(&github_user)
        .ok_or_else(|| {
            ModelRegistryError::PermissionDenied("user not mapped to OS user".to_string())
        })?
        .to_string();
    let sessions_base = (sessions_base_resolver)(&os_user).ok_or_else(|| {
        ModelRegistryError::InvalidWorkspace(
            "could not resolve this operator's sessions path".to_string(),
        )
    })?;
    let projects_dir = (projects_dir_resolver)(&os_user).ok_or_else(|| {
        ModelRegistryError::InvalidWorkspace(
            "could not resolve this operator's projects path".to_string(),
        )
    })?;
    // Every session worktree this operator has, plus every project checkout their
    // own registry names — including per-host checkouts of the same project.
    let mut roots = vec![sessions_base.join("sessions")];
    let projects =
        tddy_session_lifecycle::project_storage::read_projects_on(&tddy_fs::DiskFs, &projects_dir)
            .map_err(|e| {
                ModelRegistryError::InvalidWorkspace(format!(
                    "could not read this operator's projects: {e}"
                ))
            })?;
    for project in projects {
        roots.push(std::path::PathBuf::from(&project.main_repo_path));
        roots.extend(
            project
                .host_repo_paths
                .values()
                .map(std::path::PathBuf::from),
        );
    }
    Ok(roots)
}

/// Wake this host's idle watching orchestrators (`#activity-wake` 3/3), from the cues of the trigger
/// `open_shared` registered on the bus.
pub(super) fn start_watch_waker(shared: &Shared, hosted: &Hosted) {
    let cues = shared
        .wake_cues
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(cues) = cues {
        hosted.rpc_handlers.start_watch_waker(
            cues,
            tddy_daemon_rpc::exec_tool::watch_wake::WakeTimings::default(),
        );
    }
}

/// Run this host's automations engine (`#automations` 2/4), over the cues the bus's automations
/// trigger registered at `open_shared`. Nothing to start on a host with no automations store: the
/// cues are dropped, and the trigger's sends then fall quietly away.
pub(super) fn start_automation_runner(shared: &Shared, hosted: &Hosted) {
    if hosted.rpc_handlers.automation_engine().is_none() {
        return;
    }
    let cues = shared
        .automation_cues
        .lock()
        .unwrap_or_else(std::sync::PoisonError::into_inner)
        .take();
    if let Some(cues) = cues {
        drop(hosted.rpc_handlers.start_automation_runner(cues));
    }
}
