//! The port a reader of the inbox takes: the reads the daemon's GitHub inbox answers from its
//! cached rows.

use async_trait::async_trait;
use tddy_github_api::api::pr_api::{CheckRun, PrDetail};
use tddy_github_api::api::stacks::GithubStack;

use super::values::{Cached, EventKind, InboxError, InboxSubscription, PrCommit, PrConversation};
use super::RepoSlug;

/// Keeps one stack on the inbox's stack poll list; dropping it ends the watch, as the
/// implementation's stack watch does on drop.
pub type StackWatchGuard = Box<dyn Send>;

/// The reads of the daemon's GitHub inbox, each answered from a cached row (revalidated with its
/// stored ETag when stale).
#[async_trait]
pub trait GithubInboxReads: Send + Sync {
    /// Hear about `kinds` of change in `repo`. The repository's feed starts with its first subscriber.
    fn subscribe(&self, repo: &RepoSlug, kinds: &[EventKind]) -> InboxSubscription;

    /// A pull request by number.
    async fn pr(&self, repo: &RepoSlug, number: u64) -> Result<Cached<PrDetail>, InboxError>;

    /// The pull request whose head is `branch` (open or not), `None` when there is none.
    async fn pr_for_head(
        &self,
        repo: &RepoSlug,
        branch: &str,
    ) -> Result<Cached<Option<PrDetail>>, InboxError>;

    /// What is cached for `branch`'s PR, without any request — for callers that must never wait on
    /// GitHub (session listing).
    fn peek_pr_for_head(&self, repo: &RepoSlug, branch: &str) -> Option<Cached<Option<PrDetail>>>;

    /// The check runs at `sha`. A head with a queued or running run joins the pending-check poll.
    async fn checks_at(
        &self,
        repo: &RepoSlug,
        sha: &str,
    ) -> Result<Cached<Vec<CheckRun>>, InboxError>;

    /// A PR's reviews (with state), review comments and conversation comments.
    async fn conversation(
        &self,
        repo: &RepoSlug,
        number: u64,
    ) -> Result<Cached<PrConversation>, InboxError>;

    /// A PR's commits at `head_sha` — read once per head.
    async fn pr_commits(
        &self,
        repo: &RepoSlug,
        number: u64,
        head_sha: &str,
    ) -> Result<Cached<Vec<PrCommit>>, InboxError>;

    /// `#pr-groups` 4/5: registered stack `number`, its pull requests bottom first.
    async fn stack(&self, repo: &RepoSlug, number: u64) -> Result<Cached<GithubStack>, InboxError>;

    /// `#pr-groups` 4/5: keep stack `number` of `repo` on the stack poll list while the returned
    /// guard lives.
    fn watch_stack(&self, repo: &RepoSlug, number: u64, now_unix_ms: u64) -> StackWatchGuard;
}
