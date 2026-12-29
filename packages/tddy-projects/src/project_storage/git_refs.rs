use crate::project_storage::find_project_on;
use crate::project_storage::read_projects_on;
use crate::project_storage::write_projects_on;
use std::path::Path;
use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

/// Resolves the default remote name for a registered project.
///
/// Resolution order (no remote is assumed — `origin` is the last resort only):
/// 1. **Main worktree upstream** — `GitPlumbing::detect_default_remote_name(repo_root)`
///    reads `git rev-parse --abbrev-ref @{upstream}` and takes the segment before the first `/`.
///    This is the developer's actual remote and the most authoritative signal.
/// 2. **Project config** — [`ProjectData::remote_name`] when the main worktree has no upstream
///    (detached HEAD, fresh repo without upstream set).
/// 3. **`origin`** — last-resort fallback when neither signal is available.
pub fn effective_remote_name_for_project(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    repo_root: &Path,
) -> anyhow::Result<String> {
    log::debug!(
        "effective_remote_name_for_project: project_id={} repo_root={}",
        project_id,
        repo_root.display()
    );
    if let Some(detected) = plumbing.detect_default_remote_name(git, repo_root) {
        log::debug!(
            "effective_remote_name_for_project: project_id={} detected remote={}",
            project_id,
            detected
        );
        return Ok(detected);
    }
    let project = find_project_on(fs, projects_dir, project_id)?
        .ok_or_else(|| anyhow::anyhow!("unknown project: {}", project_id))?;
    if let Some(configured) = project
        .remote_name
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        log::debug!(
            "effective_remote_name_for_project: project_id={} configured remote={}",
            project_id,
            configured
        );
        return Ok(configured.to_string());
    }
    log::debug!(
        "effective_remote_name_for_project: project_id={} falling back to origin",
        project_id
    );
    Ok("origin".to_string())
}

/// Resolves the git integration base ref for worktree setup for a registered project.
///
/// A stored [`ProjectData::main_branch_ref`] is authoritative (validated, no probe). Legacy rows
/// without a stored ref resolve their default **live** from the repository via
/// [`GitPlumbing::resolve_default_integration_base_ref_with_remote`], using the remote resolved by
/// [`effective_remote_name_for_project`] (main worktree → project config → `origin`). The probe is
/// legacy-only and loses effect once a default is stored.
pub fn effective_integration_base_ref_for_project(
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
) -> anyhow::Result<String> {
    log::debug!(
        "effective_integration_base_ref_for_project: project_id={}",
        project_id
    );
    let project = find_project_on(fs, projects_dir, project_id)?
        .ok_or_else(|| anyhow::anyhow!("unknown project: {}", project_id))?;
    match &project.main_branch_ref {
        Some(r) => {
            tddy_git_api::api::validate_chain_pr_integration_base_ref(r)
                .map_err(|e| anyhow::anyhow!("invalid main_branch_ref: {}", e))?;
            log::info!(
                "effective_integration_base_ref_for_project: project_id={} ref={}",
                project_id,
                r
            );
            Ok(r.clone())
        }
        None => {
            log::info!(
                "effective_integration_base_ref_for_project: project_id={} resolving live from repository",
                project_id
            );
            let repo_root = std::path::Path::new(&project.main_repo_path);
            let remote = effective_remote_name_for_project(
                git,
                plumbing,
                fs,
                projects_dir,
                project_id,
                repo_root,
            )?;
            plumbing
                .resolve_default_integration_base_ref_with_remote(git, repo_root, Some(&remote))
                .map_err(|e| {
                    anyhow::anyhow!(
                        "resolve default integration base ref for project {}: {}",
                        project_id,
                        e
                    )
                })
        }
    }
}

/// Sets (or replaces) the stored default integration base ref for `project_id`.
///
/// Validates `main_branch_ref` with [`tddy_git_api::api::validate_chain_pr_integration_base_ref`] **before**
/// touching the registry, so a rejected ref never mutates `projects.yaml`. Errors when `project_id`
/// is unknown.
pub fn set_project_default_branch(
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    main_branch_ref: &str,
) -> anyhow::Result<()> {
    log::info!(
        "set_project_default_branch: project_id={} main_branch_ref={}",
        project_id,
        main_branch_ref
    );
    tddy_git_api::api::validate_chain_pr_integration_base_ref(main_branch_ref)
        .map_err(|e| anyhow::anyhow!("invalid main_branch_ref: {}", e))?;
    let mut projects = read_projects_on(fs, projects_dir)?;
    let project = projects
        .iter_mut()
        .find(|p| p.project_id == project_id)
        .ok_or_else(|| anyhow::anyhow!("unknown project: {}", project_id))?;
    project.main_branch_ref = Some(main_branch_ref.to_string());
    write_projects_on(fs, projects_dir, &projects)
}
