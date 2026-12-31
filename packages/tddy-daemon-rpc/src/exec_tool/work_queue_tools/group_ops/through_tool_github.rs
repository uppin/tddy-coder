use tddy_github_api::api::pr_api::PrDetail;

use tddy_github_api::api::stacks::GithubStack;

use crate::work_queue::stack_follow::StackFollowGithub;

use std::sync::Arc;

use crate::exec_tool::work_queue_tools::GithubSource;

/// A stack sync's GitHub reads through the tool caller's project account — the way the group tools
/// read (`#pr-groups` 1/5), not through the inbox. A stack GitHub no longer has is answered as
/// `None` only when its read says so; any other read failure refuses the sync, never
/// unregistering a stack.
pub(crate) struct ThroughToolGithub {
    pub(crate) github: GithubSource,
    pub(crate) project_id: String,
}

impl ThroughToolGithub {
    /// The adapter over `github` reading for `project_id`'s account.
    pub(crate) fn new(github: GithubSource, project_id: String) -> Self {
        Self { github, project_id }
    }

    pub(crate) fn source(&self) -> GithubSource {
        GithubSource {
            fs: self.github.fs.clone(),
            git: Arc::clone(&self.github.git),
            host_git: self.github.host_git.clone(),
            projects_dir: self.github.projects_dir.clone(),
            project_id: self.project_id.clone(),
            os_user: self.github.os_user.clone(),
            identity: self.github.identity.clone(),
            github_cli: self.github.github_cli.clone(),
            clients: self.github.clients.clone(),
        }
    }
}

#[async_trait::async_trait]
impl StackFollowGithub for ThroughToolGithub {
    async fn stack(&self, number: u64) -> Result<Option<GithubStack>, String> {
        let github = self.source();
        tokio::task::spawn_blocking(move || {
            let stacks = github
                .stacks()
                .map_err(|e| format!("the project's GitHub stacks could not be read: {e}"))?;
            stacks
                .get_stack(number)
                .map(Some)
                .map_err(|e| format!("reading stack #{number}: {e}"))
        })
        .await
        .map_err(|e| format!("the stack read failed to finish: {e}"))?
    }

    async fn pull(&self, number: u64) -> Result<PrDetail, String> {
        let github = self.source();
        tokio::task::spawn_blocking(move || {
            let gh = github
                .client()
                .map_err(|e| format!("the project's GitHub could not be reached: {e}"))?;
            gh.get_pr(number)
                .map_err(|e| format!("reading PR #{number}: {e}"))
        })
        .await
        .map_err(|e| format!("the pull request read failed to finish: {e}"))?
    }
}
