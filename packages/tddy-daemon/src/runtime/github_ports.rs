//! What this daemon reaches GitHub through: the clients the stack tools call, the probe that asks
//! who a token belongs to, and the inbox and transports of the trunk watch. The composition root
//! hands each to the crate that uses it through an interface; nothing below it names the GitHub
//! client.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_accounts_records::LinkedIdentity;
use tddy_daemon_rpc::exec_tool::work_queue_tools::{WorkQueueGithub, WorkQueueGithubClients};
use tddy_github::conditional::GithubConditionalTransports;
use tddy_github::github_rest_common::GITHUB_API_BASE;
use tddy_github::pr_api::RealGithubPrApi;
use tddy_github_api::api::stacks::GithubStackApi;
use tddy_github_inbox::GithubInbox;
use tddy_github_inbox_api::api::{GithubInboxFeed, RepoReaders};
use tddy_session_lifecycle::connection_service::session_acting_identity::AccountIdentityProbe;
use tddy_session_lifecycle::connection_service::TrunkGithub;

/// The stack tools' GitHub: the REST API itself, and the host's `gh` for stack membership.
pub(super) struct RealWorkQueueGithubClients {
    /// The filesystem port the client's session-directory reads run through.
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl RealWorkQueueGithubClients {
    /// The real clients over `fs`.
    pub(super) fn on(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }

    fn api(&self, repo: &str, token: &str) -> RealGithubPrApi {
        RealGithubPrApi::with_token(Arc::clone(&self.fs), repo, token)
    }
}

#[async_trait]
impl WorkQueueGithubClients for RealWorkQueueGithubClients {
    fn client_for(&self, repo: &str, token: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(self.api(repo, token))
    }

    fn client_without_credential(&self, repo: &str) -> Box<dyn WorkQueueGithub> {
        Box::new(RealGithubPrApi::without_credential(
            Arc::clone(&self.fs),
            repo,
        ))
    }

    fn stacks_for(&self, repo: &str, token: &str) -> Box<dyn GithubStackApi> {
        Box::new(self.api(repo, token))
    }

    async fn stack_membership(&self, repo_dir: &Path, branch: &str) -> Option<Vec<String>> {
        tddy_github::gh_stack::gh_stack_membership(Path::new("gh"), repo_dir, branch).await
    }
}

/// `GET /user` at GitHub's own API root, asked with the account's token.
pub(super) fn account_identity_probe(fs: Arc<dyn tddy_fs_contract::Fs>) -> AccountIdentityProbe {
    Arc::new(move |token: &str| {
        tddy_github::user_api::fetch_authenticated_user(fs.as_ref(), GITHUB_API_BASE, token).map(
            |user| LinkedIdentity {
                subject_id: user.id.to_string(),
                login: user.login,
            },
        )
    })
}

/// The GitHub inbox and the conditional-read transports the trunk watch is built over.
pub(super) fn trunk_github() -> TrunkGithub {
    TrunkGithub {
        inbox_over: Box::new(|readers: Arc<dyn RepoReaders>| {
            Arc::new(GithubInbox::new(readers)) as Arc<dyn GithubInboxFeed>
        }),
        transports: Arc::new(GithubConditionalTransports),
    }
}
