//! A registered project's integration base ref and remote, read from this host's registry.

use std::path::Path;

use tddy_git_exec_contract::GitProgram;
use tddy_session_lifecycle::project_storage::{
    effective_integration_base_ref_for_project, effective_remote_name_for_project,
};

/// The project's integration base ref, as `origin/main`.
pub(super) fn default_ref_of(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
) -> anyhow::Result<String> {
    effective_integration_base_ref_for_project(git, fs, projects_dir, project_id)
}

/// The remote the project's checkout at `repo_path` tracks.
pub(super) fn remote_of(
    git: &GitProgram,
    fs: &dyn tddy_fs_contract::Fs,
    projects_dir: &Path,
    project_id: &str,
    repo_path: &Path,
) -> anyhow::Result<String> {
    effective_remote_name_for_project(git, fs, projects_dir, project_id, repo_path)
}
