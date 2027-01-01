//! [`ProjectStore`] over `projects.yaml` on a filesystem port.

use std::path::Path;
use std::sync::Arc;

use tddy_git_exec_contract::GitProgram;
use tddy_projects_contract::{ProjectData, ProjectStore};

/// The registry in `<projects dir>/projects.yaml`, read and written through `fs`.
pub struct FileProjectStore {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl FileProjectStore {
    #[must_use]
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

impl ProjectStore for FileProjectStore {
    fn find_project(
        &self,
        projects_dir: &Path,
        project_id: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        super::find_project_on(&*self.fs, projects_dir, project_id)
    }

    fn find_project_by_ref(
        &self,
        projects_dir: &Path,
        project_ref: &str,
    ) -> anyhow::Result<Option<ProjectData>> {
        super::find_project_by_ref_on(&*self.fs, projects_dir, project_ref)
    }

    fn read_projects(&self, projects_dir: &Path) -> anyhow::Result<Vec<ProjectData>> {
        super::read_projects_on(&*self.fs, projects_dir)
    }

    fn main_repo_path_for_host(
        &self,
        projects_dir: &Path,
        project_id: &str,
        host_key: &str,
    ) -> anyhow::Result<Option<String>> {
        super::main_repo_path_for_host(&*self.fs, projects_dir, project_id, host_key)
    }

    fn effective_remote_name_for_project(
        &self,
        git: &GitProgram,
        plumbing: &dyn tddy_git_contract::GitPlumbing,
        projects_dir: &Path,
        project_id: &str,
        repo_root: &Path,
    ) -> anyhow::Result<String> {
        super::effective_remote_name_for_project(
            git,
            plumbing,
            &*self.fs,
            projects_dir,
            project_id,
            repo_root,
        )
    }
}
