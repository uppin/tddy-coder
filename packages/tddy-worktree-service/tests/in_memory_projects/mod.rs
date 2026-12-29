//! A project registry held in memory, in place of `projects.yaml`.
//!
//! One per test process, keyed by projects directory: every test registers its rows under its own
//! temporary directory.

#![allow(dead_code)]

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex, OnceLock};

use tddy_projects_api::api::{GitProgram, ProjectData, ProjectStore};

#[derive(Default)]
pub struct InMemoryProjects(Mutex<HashMap<PathBuf, Vec<ProjectData>>>);

impl InMemoryProjects {
    /// Appends `project` to the registry of `projects_dir`.
    pub fn add(&self, projects_dir: &Path, project: ProjectData) {
        self.0
            .lock()
            .expect("the registry lock")
            .entry(projects_dir.to_path_buf())
            .or_default()
            .push(project);
    }
}

/// The registry this test process's services and fixtures share.
pub fn shared() -> Arc<InMemoryProjects> {
    static SHARED: OnceLock<Arc<InMemoryProjects>> = OnceLock::new();
    SHARED.get_or_init(Arc::default).clone()
}

impl ProjectStore for InMemoryProjects {
    fn find_project(
        &self,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        let rows = self.read_projects(projects_dir)?;
        Ok(rows.into_iter().find(|p| p.project_id == project_id))
    }

    fn find_project_by_ref(
        &self,
        projects_dir: &Path,
        project_ref: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        let rows = self.read_projects(projects_dir)?;
        Ok(rows
            .iter()
            .find(|p| p.project_id == project_ref)
            .or_else(|| rows.iter().find(|p| p.name == project_ref))
            .cloned())
    }

    fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>> {
        let registries = self.0.lock().expect("the registry lock");
        Ok(registries.get(projects_dir).cloned().unwrap_or_default())
    }

    fn main_repo_path_for_host(
        &self,
        projects_dir: &Path,
        project_id: &str,
        host_key: &str,
    ) -> anyhow::Result<Option<String>> {
        let project = self.find_project(projects_dir, project_id)?;
        Ok(project.map(|p| {
            p.host_repo_paths
                .get(host_key)
                .filter(|path| !path.trim().is_empty())
                .cloned()
                .unwrap_or(p.main_repo_path)
        }))
    }

    fn effective_remote_name_for_project(
        &self,
        _git: &GitProgram,
        _plumbing: &dyn tddy_git_api::api::GitPlumbing,
        _projects_dir: &Path,
        _project_id: &str,
        _repo_root: &Path,
    ) -> anyhow::Result<String> {
        unimplemented!("no worktree RPC resolves a remote name")
    }
}
