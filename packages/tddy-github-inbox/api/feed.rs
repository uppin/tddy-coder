//! What the inbox's host names to drive it: how a repository is read, what one step did, and the
//! inbox itself as the host holds it.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_github_api::api::conditional::{ConditionalRead, RateLimit};
use tddy_github_api::api::trunk_feed::TrunkFeed;

use super::reads::GithubInboxReads;
use super::values::InboxError;
use super::RepoSlug;

/// Which transport reads a repository — the project's vault account over REST, or the host's `gh`.
/// Resolved on every read, so a rotated credential is picked up without a restart.
pub trait RepoReaders: Send + Sync {
    fn reader_for(&self, repo: &RepoSlug) -> Result<Arc<dyn ConditionalRead>, InboxError>;
}

/// What one `step` did.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct StepReport {
    /// GitHub requests the step made, across every repository.
    pub requests: u32,
    /// When the next step has something to do.
    pub next_step_at_unix_ms: Option<u64>,
    /// The tightest rate limit any answer reported.
    pub rate_limit: Option<RateLimit>,
}

/// The inbox as the host that drives it holds it.
#[async_trait]
pub trait GithubInboxFeed: GithubInboxReads {
    /// Advance every repository's feed to `now_unix_ms`.
    async fn step(&self, now_unix_ms: u64) -> StepReport;
    /// The trunk feed that reads through this inbox.
    fn trunk_feed(self: Arc<Self>) -> Arc<dyn TrunkFeed>;
}
