//! The port callers reach this host's project registry through.

use std::path::Path;

pub use tddy_git_exec_contract::GitProgram;

use super::ProjectData;

/// The project registry kept in one projects directory per OS user.
pub trait ProjectStore: Send + Sync {
    /// Find a project by id.
    fn find_project(
        &self,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>>;

    /// Find a project the way a caller names one: by `project_id` first, then by `name`.
    fn find_project_by_ref(
        &self,
        projects_dir: &Path,
        project_ref: &str,
    ) -> anyhow::Result<Option<ProjectData>>;

    /// Read all projects. Empty when the registry does not exist.
    fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>>;

    /// The project's main checkout path on `host_key` (a daemon instance id).
    fn main_repo_path_for_host(
        &self,
        projects_dir: &Path,
        project_id: &str,
        host_key: &str,
    ) -> anyhow::Result<Option<String>>;

    /// The default remote name of a registered project whose main worktree is `repo_root`.
    fn effective_remote_name_for_project(
        &self,
        git: &GitProgram,
        plumbing: &dyn tddy_git_api::api::GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
        repo_root: &Path,
    ) -> anyhow::Result<String>;
}
