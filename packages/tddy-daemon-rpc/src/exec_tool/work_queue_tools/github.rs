//! How a stack tool reaches GitHub: as the **project's account**, for the project's repository.
//!
//! Everything is read from the project's row when a tool asks, never at construction: the plan
//! writers reach no GitHub and must not fail for want of a token.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_agent_launch::session_acting_identity::{local_gh_github_token, SessionAccountAccess};
use tddy_github_api::api::pr_api::owner_repo_from_remote_url;
use tddy_github_api::api::stacks::GithubStackApi;
use tddy_host_service_api::api::github_cli::HostGithubCli;
use tddy_projects::project_storage::{
    effective_integration_base_ref_for_project, find_project_on, ProjectData,
};

use super::{attached_github, AttachedGithub, RecordingGithubClient, WorkQueueGithub};

/// The project, its repository and its account, for one stack-tool call.
pub(super) struct GithubSource {
    /// The filesystem port the project's row is read through.
    pub(super) fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The git the project's default branch is read with.
    pub(super) git: tddy_git_exec_contract::GitResolver,
    /// The host's git operations; `None` refuses, by name, the default branch read.
    pub(super) host_git: crate::HostGitSlot,
    /// The host's `projects.yaml` directory (also the stack store's).
    pub(super) projects_dir: PathBuf,
    pub(super) project_id: String,
    pub(super) os_user: String,
    /// The signed-in person's vault, which a project's assigned GitHub account is read from.
    pub(super) identity: SessionAccountAccess,
    /// The `gh` a Local gh project's token is asked of.
    pub(super) github_cli: Arc<dyn HostGithubCli>,
    pub(super) clients: AttachedGithub,
}

impl GithubSource {
    fn project(&self) -> Result<ProjectData, String> {
        find_project_on(self.fs.as_ref(), &self.projects_dir, &self.project_id)
            .map_err(|e| format!("project {} could not be read: {e:#}", self.project_id))?
            .ok_or_else(|| format!("project {} is not registered on this host", self.project_id))
    }

    /// `owner/repo` of the project's repository.
    pub(super) fn repo(&self) -> Result<String, String> {
        repo_of(&self.project()?)
    }

    /// A client for the project's repository, authenticated as the project's account: the host's
    /// own `gh` login for a Local gh project, else the account the row assigns, from the vault.
    pub(super) fn client(&self) -> Result<Box<dyn WorkQueueGithub>, String> {
        let (repo, token) = (self.repo()?, self.token()?);
        let client = attached_github(&self.clients)?.client_for(&repo, &token);
        Ok(if self.project()?.local_gh {
            // The host's `gh` token, not the vault's: its 401 says nothing about the sign-in.
            client
        } else {
            RecordingGithubClient::wrap_vault_client(client, self.identity.clone())
        })
    }

    /// A registered-stack reader for the project's repository, as the project's account.
    pub(super) fn stacks(&self) -> Result<Box<dyn GithubStackApi>, String> {
        let repo = self.repo()?;
        let token = self.token()?;
        Ok(attached_github(&self.clients)?.stacks_for(&repo, &token))
    }

    /// The project account's token: the host's own `gh` login for a Local gh project, else the
    /// account the row assigns, from the vault.
    fn token(&self) -> Result<String, String> {
        let project = self.project()?;
        if project.local_gh {
            local_gh_github_token(&self.github_cli, &self.os_user, &project.git_url)
        } else {
            self.identity
                .acting_token(&project.accounts)
                .map(|acting| acting.token)
                .map_err(|refusal| refusal.to_string())
        }
    }

    /// The project's integration base ref, as `origin/main`.
    pub(super) fn default_branch(&self) -> Result<String, String> {
        let host_git = crate::installed_host_git(&self.host_git)
            .map_err(|status| status.message().to_string())?;
        effective_integration_base_ref_for_project(
            &(self.git)().map_err(|e| e.to_string())?,
            &*host_git,
            self.fs.as_ref(),
            &self.projects_dir,
            &self.project_id,
        )
        .map_err(|e| format!("could not resolve the project's default branch: {e:#}"))
    }
}

fn repo_of(project: &ProjectData) -> Result<String, String> {
    owner_repo_from_remote_url(&project.git_url).ok_or_else(|| {
        format!(
            "project {} names no GitHub repository: its git url is {:?}",
            project.project_id, project.git_url
        )
    })
}
