//! A registered project's integration base ref and remote, read from this host's registry.

use std::path::Path;

use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;

use crate::api::ProjectRegistry;

/// The project's integration base ref, as `origin/main`.
pub(super) fn default_ref_of(
    registry: &dyn ProjectRegistry,
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    projects_dir: &Path,
    project_id: &str,
) -> anyhow::Result<String> {
    registry.default_ref(git, plumbing, projects_dir, project_id)
}

/// The remote the project's checkout at `repo_path` tracks.
pub(super) fn remote_of(
    registry: &dyn ProjectRegistry,
    git: &GitProgram,
    plumbing: &dyn GitPlumbing,
    projects_dir: &Path,
    project_id: &str,
    repo_path: &Path,
) -> anyhow::Result<String> {
    registry.remote(git, plumbing, projects_dir, project_id, repo_path)
}
