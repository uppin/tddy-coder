//! GitHub pull-request events become activities an orchestrator can watch (work item n21).
//!
//! A session **subscribes to a pull request** ([`PrSubscription`]) — the daemon subscribes a work
//! queue's owner to every PR assigned to one of its items, and unsubscribes it when the PR is
//! unassigned or the session stops. [`PrWatcher`] **never polls**: the daemon's `GithubInbox`
//! already reads each repository's events feed (one conditional request per repository per
//! `X-Poll-Interval`, a `304` costing no quota) and announces which PR rows changed. The wiring
//! calls [`PrWatcher::on_pr_changed`] for each such announcement; the watcher reads the PR's new
//! [`PrSnapshot`] through [`PrSnapshotSource`] (the inbox's cache, revalidated by ETag), diffs it
//! against the last one it saw ([`pr_changes`]) and publishes each change, once per subscriber, as a
//! [`SessionNotificationSource::GithubPr`] activity of **that subscriber's own session** — read by a
//! self-watch of kind `github_pr`.
//!
//! A PR nobody subscribes to is never read. Its first subscriber reads its baseline snapshot, which
//! announces nothing.
//!
//! TODO(n21 green): everything below `todo!`s — this is the red-phase contract.

use std::sync::Arc;

use async_trait::async_trait;

use tddy_daemon_kernel::session_notification::SessionNotificationSource;

use crate::session_notifications::SessionNotificationBus;
pub use crate::trunk_watch::SubscriberLiveness;

/// A repository, `owner/name`.
#[derive(Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord)]
pub struct PrRepo {
    pub owner: String,
    pub name: String,
}

/// One session subscribed to one pull request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSubscription {
    pub session_id: String,
    pub os_user: String,
    pub project_id: String,
    pub repo: PrRepo,
    pub number: u64,
}

/// A pull request's lifecycle state.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Open,
    Closed,
    Merged,
}

/// The settled verdict of a head commit's check runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ChecksState {
    /// At least one run is queued or in progress.
    Pending,
    /// Every run finished and none failed.
    Passed,
    /// Every run finished; these failed (names, sorted).
    Failed { failing: Vec<String> },
}

/// What the watcher compares: one PR as the inbox last answered it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSnapshot {
    pub number: u64,
    pub title: String,
    pub state: PrState,
    pub draft: bool,
    pub head_sha: String,
    /// The merge commit, when merged.
    pub merge_sha: Option<String>,
    /// `None` when the head has no check runs (yet).
    pub checks: Option<ChecksState>,
    /// Submitted reviews, by `(author, state)` in submission order (`APPROVED`,
    /// `CHANGES_REQUESTED`, `COMMENTED`).
    pub reviews: Vec<(String, String)>,
    /// Issue comments plus review comments.
    pub comment_count: u32,
}

/// One change between two snapshots of a PR.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrChange {
    Merged {
        sha: Option<String>,
    },
    Closed,
    Reopened,
    ReadyForReview,
    ConvertedToDraft,
    /// The head moved (a push or a force-push), short SHAs.
    HeadPushed {
        from: String,
        to: String,
    },
    /// The head's checks settled — reported once per head, on the move out of `Pending` (or
    /// straight to settled).
    ChecksPassed,
    ChecksFailed {
        failing: Vec<String>,
    },
    /// A review was submitted.
    Reviewed {
        author: String,
        state: String,
    },
    /// `count` new comments.
    Commented {
        count: u32,
    },
}

/// The changes from `before` to `after`, in the order above. `before == None` is the baseline:
/// no changes.
pub fn pr_changes(before: Option<&PrSnapshot>, after: &PrSnapshot) -> Vec<PrChange> {
    let _ = (before, after);
    todo!("n21 green: diff two PR snapshots")
}

/// The one line `change` of `pr` in `repo` is announced as, e.g.
/// `acme/app#42 (Add login): checks failed: lint, test`.
pub fn pr_activity_text(repo: &PrRepo, pr: &PrSnapshot, change: &PrChange) -> String {
    let _ = (repo, pr, change);
    todo!("n21 green: one line per PR change")
}

/// Reads a PR's current snapshot — in the daemon, from the `GithubInbox` cache (`pr`,
/// `checks_at`, `conversation`), which revalidates by ETag.
#[async_trait]
pub trait PrSnapshotSource: Send + Sync {
    async fn snapshot(&self, repo: &PrRepo, number: u64) -> Result<PrSnapshot, String>;
}

/// The central PR watch.
pub struct PrWatcher {
    source: Arc<dyn PrSnapshotSource>,
    liveness: Arc<dyn SubscriberLiveness>,
    bus: Arc<SessionNotificationBus>,
}

impl PrWatcher {
    pub fn new(
        source: Arc<dyn PrSnapshotSource>,
        liveness: Arc<dyn SubscriberLiveness>,
        bus: Arc<SessionNotificationBus>,
    ) -> Self {
        Self {
            source,
            liveness,
            bus,
        }
    }

    /// Subscribe. A PR's first subscriber reads its baseline snapshot (an error names why it
    /// cannot be read, and nothing is subscribed); later subscribers share it. Subscribing twice is
    /// one subscription.
    pub async fn subscribe(&self, subscription: PrSubscription) -> Result<(), String> {
        let _ = (subscription, &self.source, &self.liveness, &self.bus);
        todo!("n21 green: subscribe a session to a PR")
    }

    /// Unsubscribe `session_id` from `repo#number`.
    pub fn unsubscribe(&self, session_id: &str, repo: &PrRepo, number: u64) {
        let _ = (session_id, repo, number);
        todo!("n21 green: unsubscribe")
    }

    /// Unsubscribe `session_id` from every PR.
    pub fn unsubscribe_session(&self, session_id: &str) {
        let _ = session_id;
        todo!("n21 green: unsubscribe a session everywhere")
    }

    /// The repositories with at least one live subscriber — the ones the wiring keeps an inbox
    /// subscription open for — sorted.
    pub fn watched_repos(&self) -> Vec<PrRepo> {
        todo!("n21 green: watched repos")
    }

    /// The inbox announced that `repo#number` changed: drop subscribers no longer live, and if any
    /// is left, read its snapshot, diff it and publish each change to each subscriber. A PR nobody
    /// subscribes to is not read. A read error is logged and keeps the last snapshot. Returns how
    /// many activities were published.
    pub async fn on_pr_changed(&self, repo: &PrRepo, number: u64, now_unix_ms: u64) -> usize {
        let _ = (
            repo,
            number,
            now_unix_ms,
            SessionNotificationSource::GithubPr,
        );
        todo!("n21 green: read, diff, publish")
    }
}
