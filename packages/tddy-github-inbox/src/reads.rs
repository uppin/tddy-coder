//! [`GithubInbox`] as a [`GithubInboxReads`]: each port method calls the inherent one.

use async_trait::async_trait;
use tddy_github_api::api::pr_api::{CheckRun, PrDetail};
use tddy_github_api::api::stacks::GithubStack;

use crate::api::{
    Cached, EventKind, GithubInboxReads, InboxError, InboxSubscription, PrCommit, PrConversation,
    StackWatchGuard,
};
use crate::{GithubInbox, RepoSlug};

#[async_trait]
impl GithubInboxReads for GithubInbox {
    fn subscribe(&self, repo: &RepoSlug, kinds: &[EventKind]) -> InboxSubscription {
        GithubInbox::subscribe(self, repo, kinds)
    }

    async fn pr(&self, repo: &RepoSlug, number: u64) -> Result<Cached<PrDetail>, InboxError> {
        GithubInbox::pr(self, repo, number).await
    }

    async fn pr_for_head(
        &self,
        repo: &RepoSlug,
        branch: &str,
    ) -> Result<Cached<Option<PrDetail>>, InboxError> {
        GithubInbox::pr_for_head(self, repo, branch).await
    }

    fn peek_pr_for_head(&self, repo: &RepoSlug, branch: &str) -> Option<Cached<Option<PrDetail>>> {
        GithubInbox::peek_pr_for_head(self, repo, branch)
    }

    async fn checks_at(
        &self,
        repo: &RepoSlug,
        sha: &str,
    ) -> Result<Cached<Vec<CheckRun>>, InboxError> {
        GithubInbox::checks_at(self, repo, sha).await
    }

    async fn conversation(
        &self,
        repo: &RepoSlug,
        number: u64,
    ) -> Result<Cached<PrConversation>, InboxError> {
        GithubInbox::conversation(self, repo, number).await
    }

    async fn pr_commits(
        &self,
        repo: &RepoSlug,
        number: u64,
        head_sha: &str,
    ) -> Result<Cached<Vec<PrCommit>>, InboxError> {
        GithubInbox::pr_commits(self, repo, number, head_sha).await
    }

    async fn stack(&self, repo: &RepoSlug, number: u64) -> Result<Cached<GithubStack>, InboxError> {
        GithubInbox::stack(self, repo, number).await
    }

    fn watch_stack(&self, repo: &RepoSlug, number: u64, now_unix_ms: u64) -> StackWatchGuard {
        Box::new(GithubInbox::watch_stack(self, repo, number, now_unix_ms))
    }
}
