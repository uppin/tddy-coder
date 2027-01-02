//! How a project row becomes a `ProjectEntry`, and how a listing gathers its peers' rows.
//!
//! Moved from `tddy-session-lifecycle` with the project handlers, their only callers:
//! `merge_listed_projects_with_peers` from `connection_service.rs`, the other two from its
//! `hooks_and_urls` module.

use std::path::Path;
use tddy_git_exec_contract::GitProgram;

use tddy_host_service_api::api::multi_host::EligibleDaemonSource;
use tddy_projects::project_storage;
use tddy_service_interface::proto::project::ProjectEntry as ProtoProjectEntry;

/// Merge local `ListProjects` rows with [`EligibleDaemonSource::peer_project_entries`].
pub(super) async fn merge_listed_projects_with_peers(
    eligible: &dyn EligibleDaemonSource,
    session_token: &str,
    local: Vec<ProtoProjectEntry>,
) -> Vec<ProtoProjectEntry> {
    let peer_rows = eligible.peer_project_entries(session_token).await;
    log::debug!(
        target: "tddy_daemon::connection_service",
        "merge_listed_projects_with_peers: local_rows={} peer_rows={} (session_token len={})",
        local.len(),
        peer_rows.len(),
        session_token.len()
    );
    let mut merged = local;
    let n_append = peer_rows.len();
    merged.extend(peer_rows);
    log::info!(
        target: "tddy_daemon::connection_service",
        "merge_listed_projects_with_peers: merged_total={} appended_from_peers={}",
        merged.len(),
        n_append
    );
    merged
}

/// Resolves the default remote name for a registered project, degrading to an empty string when the
/// resolver itself errors (e.g. unreadable `projects.yaml`) so a list RPC never fails on a single
/// bad row. On a supervised cross-user host the upstream probe runs through `os_user`'s shell.
pub(super) async fn resolve_default_remote_or_empty(
    git: &GitProgram,
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    host_git: &std::sync::Arc<dyn tddy_git_api::api::HostGit>,
    projects_dir: &Path,
    project_id: &str,
    repo_root: &Path,
    os_user: &str,
) -> String {
    use tddy_session_lifecycle::connection_service::as_user_project_git;
    as_user_project_git::effective_remote_name_for_project_as_user(
        git,
        fs,
        host_git,
        os_user,
        as_user_project_git::RemoteNameQuery {
            projects: &tddy_projects::project_storage::FileProjectStore::new(fs.clone()),
            projects_dir,
            project_id,
            repo_root,
        },
    )
    .await
    .unwrap_or_default()
}

/// Builds a proto [`ProjectEntry`] from a stored [`project_storage::ProjectData`] plus the resolved
/// `default_remote`. Centralizing the mapping keeps every response (ListProjects, CreateProject,
/// AddProjectToHost, SetProjectDefaultBranch) consistent as fields are added.
pub(super) fn project_entry_from(
    p: &project_storage::ProjectData,
    daemon_instance_id: String,
    default_remote: String,
) -> ProtoProjectEntry {
    ProtoProjectEntry {
        project_id: p.project_id.clone(),
        name: p.name.clone(),
        git_url: p.git_url.clone(),
        main_repo_path: p.main_repo_path.clone(),
        daemon_instance_id,
        main_branch_ref: p.main_branch_ref.clone().unwrap_or_default(),
        default_remote,
        accounts: p
            .accounts
            .iter()
            .map(
                |a| tddy_service_interface::proto::project::AccountAssignment {
                    provider: a.provider.clone(),
                    account_id: a.account_id.clone(),
                },
            )
            .collect(),
        local_gh: p.local_gh,
        home_session_id: p.home_session_id.clone().unwrap_or_default(),
        orchestrator_defaults: p.orchestrator_defaults.as_ref().and_then(|d| {
            (d.model.is_some()
                || d.effort.is_some()
                || d.provider_account_id.is_some()
                || d.session_type.is_some())
            .then(
                || tddy_service_interface::proto::project::OrchestratorDefaults {
                    model: d.model.clone().unwrap_or_default(),
                    effort: d.effort.clone().unwrap_or_default(),
                    provider_account_id: d.provider_account_id.clone().unwrap_or_default(),
                    session_type: d.session_type.clone().unwrap_or_default(),
                },
            )
        }),
        deleted_at: p.lifecycle.deleted_at.clone().unwrap_or_default(),
        deleted_by: p.lifecycle.deleted_by.clone().unwrap_or_default(),
        restored_at: p.lifecycle.restored_at.clone().unwrap_or_default(),
    }
}
