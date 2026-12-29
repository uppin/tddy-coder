//! The project registry this crate's unit tests hand the code under test: rows held in memory.

use std::path::Path;

use tddy_projects_api::api::{GitProgram, ProjectData, ProjectStore};

/// Whatever rows a test registers, served for any projects directory.
#[derive(Default)]
pub struct Projects(pub Vec<ProjectData>);

impl ProjectStore for Projects {
    fn find_project(
        &self,
        _projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        Ok(self.0.iter().find(|p| p.project_id == project_id).cloned())
    }

    fn find_project_by_ref(
        &self,
        _projects_dir: &Path,
        _project_ref: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        unimplemented!("a host document names its project by id")
    }

    fn read_projects(&self, _projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>> {
        Ok(self.0.clone())
    }

    fn main_repo_path_for_host(
        &self,
        _projects_dir: &Path,
        _project_id: &str,
        _host_key: &str,
    ) -> anyhow::Result<Option<String>> {
        unimplemented!("a host document reads no per-host path")
    }

    fn effective_remote_name_for_project(
        &self,
        _git: &GitProgram,
        _plumbing: &dyn tddy_git_api::api::GitPlumbing,
        _projects_dir: &Path,
        _project_id: &str,
        _repo_root: &Path,
    ) -> anyhow::Result<String> {
        unimplemented!("a host document resolves no remote")
    }
}
