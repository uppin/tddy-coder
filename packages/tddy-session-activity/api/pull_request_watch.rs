//! The port a work-queue edit syncs its owner's pull-request subscriptions through. Watching the
//! pull requests stays in the implementation's `pr_activity`.

use async_trait::async_trait;
use tddy_session_activity_rules::pull_requests::PrRepo;

/// The pull-request subscriptions of this host's sessions.
#[async_trait]
pub trait PullRequestWatch: Send + Sync {
    /// The PRs `session_id` subscribes to, as `(repo, number)` sorted — what a sync reconciles
    /// against.
    fn subscriptions_of(&self, session_id: &str) -> Vec<(PrRepo, u64)>;

    /// Make `session`'s subscriptions to `repo` the PRs `assigned` names: every PR in `assigned`
    /// subscribed, every other subscription of the session to this repo unsubscribed.
    async fn sync_session(
        &self,
        os_user: &str,
        project_id: &str,
        session_id: &str,
        repo: &PrRepo,
        assigned: &[u64],
    );
}
