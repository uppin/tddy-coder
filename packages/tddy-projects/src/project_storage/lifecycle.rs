use crate::project_storage::find_project_on;
use crate::project_storage::read_projects_on;
use crate::project_storage::write_projects_on;
use crate::project_storage::ProjectData;
use crate::project_storage::ProjectLifecycle;
use std::path::Path;

/// The time a lifecycle event is stamped with: RFC 3339 in UTC, to the millisecond.
pub fn lifecycle_timestamp_now() -> String {
    chrono::Utc::now().to_rfc3339_opts(chrono::SecondsFormat::Millis, true)
}

/// A project name as `CreateProject` accepts one, trimmed: not empty, no `/`, no `..`. The name is
/// also the default clone directory, which is why it may not be a path.
pub fn validate_project_name(name: &str) -> Result<&str, String> {
    let name = name.trim();
    if name.is_empty() {
        return Err("project name is required".to_string());
    }
    if name.contains('/') || name.contains("..") {
        return Err("invalid project name".to_string());
    }
    Ok(name)
}

/// Apply `change` to `project_id`'s row and write the registry when it reports a change. `None`
/// when the project is not registered here (nothing is written); otherwise the row as stored.
pub(super) fn update_project_row(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    change: impl FnOnce(&mut ProjectData) -> bool,
) -> anyhow::Result<Option<ProjectData>> {
    let mut projects = read_projects_on(fs, projects_dir)?;
    let Some(project) = projects.iter_mut().find(|p| p.project_id == project_id) else {
        return Ok(None);
    };
    let changed = change(project);
    let row = project.clone();
    if changed {
        write_projects_on(fs, projects_dir, &projects)?;
    }
    Ok(Some(row))
}

/// Edit `project_id`'s row: `Some(value)` replaces a field, `None` leaves it as stored. `None` is
/// returned when the project is not registered here.
///
/// `name` is the display name; `git_url` is the project's repository identity, the same on every
/// host; `main_repo_path` is this host's own checkout path, so only the host applying the change
/// writes it.
pub fn update_project(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    name: Option<&str>,
    git_url: Option<&str>,
    main_repo_path: Option<&str>,
) -> anyhow::Result<Option<ProjectData>> {
    log::info!(
        "update_project: project_id={project_id} name={} git_url={} main_repo_path={}",
        name.map(|_| "set").unwrap_or("-"),
        git_url.map(|_| "set").unwrap_or("-"),
        main_repo_path.map(|_| "set").unwrap_or("-")
    );
    update_project_row(fs, projects_dir, project_id, |p| {
        let mut changed = false;
        if let Some(name) = name {
            changed |= p.name != name;
            p.name = name.to_string();
        }
        if let Some(git_url) = git_url {
            changed |= p.git_url != git_url;
            p.git_url = git_url.to_string();
        }
        if let Some(main_repo_path) = main_repo_path {
            changed |= p.main_repo_path != main_repo_path;
            p.main_repo_path = main_repo_path.to_string();
        }
        changed
    })
}

/// Tombstone `project_id` as deleted at `deleted_at` by `deleted_by`. Only the row changes —
/// nothing the project owns on disk is touched. An already deleted project keeps its first
/// tombstone. `None` when it is not registered here.
pub fn mark_project_deleted(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    deleted_at: &str,
    deleted_by: &str,
) -> anyhow::Result<Option<ProjectData>> {
    log::info!("mark_project_deleted: project_id={project_id} deleted_by={deleted_by}");
    update_project_row(fs, projects_dir, project_id, |p| {
        if p.is_deleted() {
            return false;
        }
        p.lifecycle.deleted_at = Some(deleted_at.to_string());
        p.lifecycle.deleted_by = Some(deleted_by.to_string());
        true
    })
}

/// Clear `project_id`'s tombstone, recording `restored_at`. A live project is left as it is.
/// `None` when it is not registered here.
pub fn mark_project_restored(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    restored_at: &str,
) -> anyhow::Result<Option<ProjectData>> {
    log::info!("mark_project_restored: project_id={project_id}");
    update_project_row(fs, projects_dir, project_id, |p| {
        if !p.is_deleted() {
            return false;
        }
        p.lifecycle = ProjectLifecycle {
            restored_at: Some(restored_at.to_string()),
            ..ProjectLifecycle::default()
        };
        true
    })
}

/// Adopt `winner` — another host's lifecycle for `project_id` — when it is newer than this row's,
/// as [`ProjectLifecycle::newest`] decides. `true` when the row changed; an unregistered project
/// changes nothing.
pub fn adopt_project_lifecycle(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    winner: &ProjectLifecycle,
) -> anyhow::Result<bool> {
    let mut adopted = false;
    update_project_row(fs, projects_dir, project_id, |p| {
        if &p.lifecycle == winner || ProjectLifecycle::newest([&p.lifecycle, winner]) != *winner {
            return false;
        }
        log::info!(
            "adopt_project_lifecycle: project_id={project_id} deleted={}",
            winner.is_deleted()
        );
        p.lifecycle = winner.clone();
        adopted = true;
        true
    })?;
    Ok(adopted)
}

/// A deleted project on this host for the same repository (`git_url`, compared trimmed) or the
/// same checkout (`main_repo_path`) — what creating that repository again restores.
pub fn find_deleted_project_matching(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    git_url: &str,
    main_repo_path: &str,
) -> anyhow::Result<Option<ProjectData>> {
    let git_url = git_url.trim();
    Ok(read_projects_on(fs, projects_dir)?.into_iter().find(|p| {
        p.is_deleted()
            && ((!git_url.is_empty() && p.git_url.trim() == git_url)
                || (!main_repo_path.is_empty() && p.main_repo_path == main_repo_path))
    }))
}

/// Refuse new work — a session start, a resume, a project-home tool — on a deleted project,
/// naming it and saying how to bring it back.
pub fn refuse_if_deleted(project: &ProjectData) -> Result<(), tddy_rpc::Status> {
    if !project.is_deleted() {
        return Ok(());
    }
    Err(tddy_rpc::Status::failed_precondition(format!(
        "project {} ({}) is deleted; restore it to use it again",
        project.name, project.project_id
    )))
}

/// [`refuse_if_deleted`] for `project_id` as this host's registry holds it. A project this host
/// does not register is not refused here: whatever resolves it next says what is missing.
pub fn refuse_if_project_deleted(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
) -> Result<(), tddy_rpc::Status> {
    match find_project_on(fs, projects_dir, project_id)
        .map_err(|e| tddy_rpc::Status::internal(format!("read project registry: {e}")))?
    {
        Some(project) => refuse_if_deleted(&project),
        None => Ok(()),
    }
}
