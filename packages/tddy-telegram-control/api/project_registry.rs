//! The project registry reads the workflow spawn and its pickers run against.
//!
//! The registry rows are `tddy-projects`' own (`ProjectData` in its interface); what the
//! control plane additionally reads — a project's integration base ref and its checkout's
//! remote, resolved live from git when the row stores none — used to name that crate's
//! storage module through the `tddy-session-lifecycle` facade. The four reads are one port
//! here instead, implemented by `tddy-daemon`'s wiring over the registry's file store and
//! its git-ref rules.

use std::path::Path;

use tddy_git_api::api::GitPlumbing;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectData;

/// This host's project registry, as the Telegram workflow flow reads it.
pub trait ProjectRegistry: Send + Sync {
    /// Every project registered in `projects_dir`. Empty when the registry does not exist.
    fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>>;

    /// The project `project_id` names in `projects_dir`, or `None` when it names none.
    fn find_project(
        &self,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>>;

    /// The project's integration base ref, as `origin/main`: the row's stored ref, or the
    /// ref its repository resolves live when it stores none.
    fn default_ref(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<String>;

    /// The remote the project's checkout at `repo_path` tracks.
    fn remote(
        &self,
        git: &GitProgram,
        plumbing: &dyn GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
        repo_path: &Path,
    ) -> anyhow::Result<String>;
}

/// A registry that holds no projects: every read is empty and every ref is refused. What a
/// workflow spawn built without the daemon's registry — a test fixture that does not inject
/// one — is given.
pub struct NoProjectRegistry;

impl ProjectRegistry for NoProjectRegistry {
    fn read_projects(&self, _projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>> {
        Ok(Vec::new())
    }

    fn find_project(
        &self,
        _projects_dir: &Path,
        _project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        Ok(None)
    }

    fn default_ref(
        &self,
        _git: &GitProgram,
        _plumbing: &dyn GitPlumbing,
        _projects_dir: &Path,
        _project_id: &str,
    ) -> anyhow::Result<String> {
        anyhow::bail!("project registry not configured")
    }

    fn remote(
        &self,
        _git: &GitProgram,
        _plumbing: &dyn GitPlumbing,
        _projects_dir: &Path,
        _project_id: &str,
        _repo_path: &Path,
    ) -> anyhow::Result<String> {
        anyhow::bail!("project registry not configured")
    }
}
