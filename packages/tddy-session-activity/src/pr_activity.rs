//! GitHub pull-request events become activities an orchestrator can watch.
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
//! announces nothing; after a daemon restart the first observation is a fresh baseline too, so
//! nothing is replayed. A PR stays watched once it merges or closes — its subscriber still hears of
//! a reopen or a late review — and [`PrWatcher::sweep`] drops it once it has been merged or closed
//! for more than a day.
//!
//! PR events **never wake anyone**: they are published as `Activity`, never `AttentionRequired`,
//! and the idle waker takes no `GithubPr` notification — a PR event reaches its subscriber through
//! a watch's wait or monitor, never as an injected turn.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;

use tddy_daemon_kernel::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};

use crate::session_notifications::SessionNotificationBus;
pub use crate::trunk_watch::SubscriberLiveness;

/// How long a PR stays watched after it merged or closed. A PR settled for more than this is
/// dropped at the next sweep; one settled less than this is still watched.
pub const SETTLED_WATCH: Duration = Duration::from_secs(24 * 60 * 60);

/// The label a PR activity carries: it belongs to the subscriber, not to a repository — the same
/// label a trunk activity carries.
const ACTIVITY_LABEL: &str = "orchestrator";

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

impl PrSnapshot {
    /// Whether the PR has settled: merged or closed. Such a PR is still watched — for
    /// [`SETTLED_WATCH`] — and then dropped.
    fn settled(&self) -> bool {
        matches!(self.state, PrState::Closed | PrState::Merged)
    }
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
    let Some(before) = before else {
        return vec![];
    };
    let mut changes = Vec::new();

    match (before.state, after.state) {
        (PrState::Open, PrState::Merged) | (PrState::Closed, PrState::Merged) => {
            changes.push(PrChange::Merged {
                sha: after.merge_sha.clone(),
            });
        }
        (PrState::Open, PrState::Closed) | (PrState::Merged, PrState::Closed) => {
            changes.push(PrChange::Closed);
        }
        (PrState::Closed, PrState::Open) | (PrState::Merged, PrState::Open) => {
            changes.push(PrChange::Reopened);
        }
        (PrState::Open | PrState::Closed | PrState::Merged, _) => {}
    }

    match (before.draft, after.draft) {
        (true, false) => changes.push(PrChange::ReadyForReview),
        (false, true) => changes.push(PrChange::ConvertedToDraft),
        _ => {}
    }

    if before.head_sha != after.head_sha {
        changes.push(PrChange::HeadPushed {
            from: short(&before.head_sha).to_string(),
            to: short(&after.head_sha).to_string(),
        });
    }

    // Once per head: announced on the move out of unsettled, or when a new head already answers
    // settled. A settled head that settles differently announces nothing more.
    let head_moved = before.head_sha != after.head_sha;
    let before_settled = matches!(
        before.checks,
        Some(ChecksState::Passed) | Some(ChecksState::Failed { .. })
    );
    if !before_settled || head_moved {
        match &after.checks {
            Some(ChecksState::Passed) => changes.push(PrChange::ChecksPassed),
            Some(ChecksState::Failed { failing }) => {
                changes.push(PrChange::ChecksFailed {
                    failing: failing.clone(),
                });
            }
            _ => {}
        }
    }

    for review in &after.reviews {
        if !before.reviews.contains(review) {
            changes.push(PrChange::Reviewed {
                author: review.0.clone(),
                state: review.1.clone(),
            });
        }
    }
    if after.comment_count > before.comment_count {
        changes.push(PrChange::Commented {
            count: after.comment_count - before.comment_count,
        });
    }

    changes
}

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// The one line `change` of `pr` in `repo` is announced as, e.g.
/// `acme/app#42 (Add login): checks failed: lint, test`.
pub fn pr_activity_text(repo: &PrRepo, pr: &PrSnapshot, change: &PrChange) -> String {
    let what = match change {
        PrChange::Merged { sha } => match sha {
            Some(sha) => format!("merged as {}", short(sha)),
            None => "merged".to_string(),
        },
        PrChange::Closed => "closed".to_string(),
        PrChange::Reopened => "reopened".to_string(),
        PrChange::ReadyForReview => "ready for review".to_string(),
        PrChange::ConvertedToDraft => "converted to draft".to_string(),
        PrChange::HeadPushed { from, to } => format!("pushed {from} -> {to}"),
        PrChange::ChecksPassed => "checks passed".to_string(),
        PrChange::ChecksFailed { failing } => format!("checks failed: {}", failing.join(", ")),
        PrChange::Reviewed { author, state } => format!("reviewed by {author}: {state}"),
        PrChange::Commented { count } => {
            format!("{count} new comment{}", if *count == 1 { "" } else { "s" })
        }
    };
    format!(
        "{}/{}#{} ({}): {what}",
        repo.owner, repo.name, pr.number, pr.title
    )
}

/// Reads a PR's current snapshot — in the daemon, from the `GithubInbox` cache (`pr`,
/// `checks_at`, `conversation`), which revalidates by ETag.
#[async_trait]
pub trait PrSnapshotSource: Send + Sync {
    async fn snapshot(&self, repo: &PrRepo, number: u64) -> Result<PrSnapshot, String>;
}

/// One PR's watch state: the snapshot last read, who subscribes, and when the PR was first seen
/// settled (merged or closed) — `None` while it is open, or until an observation sees it settled.
struct PrEntry {
    snapshot: Option<PrSnapshot>,
    subscribers: Vec<PrSubscription>,
    settled_at_unix_ms: Option<u64>,
}

impl PrEntry {
    fn subscribers_live(&mut self, liveness: &dyn SubscriberLiveness) {
        self.subscribers.retain(|s| liveness.is_live(&s.session_id));
    }
}

/// The central PR watch.
pub struct PrWatcher {
    source: Arc<dyn PrSnapshotSource>,
    liveness: Arc<dyn SubscriberLiveness>,
    bus: Arc<SessionNotificationBus>,
    prs: Mutex<HashMap<(PrRepo, u64), PrEntry>>,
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
            prs: Mutex::new(HashMap::new()),
        }
    }

    fn prs(&self) -> std::sync::MutexGuard<'_, HashMap<(PrRepo, u64), PrEntry>> {
        self.prs.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Subscribe. A PR's first subscriber reads its baseline snapshot (an error names why it
    /// cannot be read, and nothing is subscribed); later ones share it. Subscribing twice is
    /// one subscription.
    pub async fn subscribe(&self, subscription: PrSubscription) -> Result<(), String> {
        let key = (subscription.repo.clone(), subscription.number);
        // The first subscriber reads the baseline: what the PR is now announces nothing. Read
        // before the lock, so no lock is held across the read; a subscriber that raced us in
        // shares its baseline and ours is dropped.
        if !self.prs().contains_key(&key) {
            let snapshot = self
                .source
                .snapshot(&subscription.repo, subscription.number)
                .await?;
            let mut prs = self.prs();
            let entry = prs.entry(key).or_insert_with(|| PrEntry {
                snapshot: Some(snapshot),
                subscribers: Vec::new(),
                settled_at_unix_ms: None,
            });
            entry
                .subscribers
                .retain(|s| s.session_id != subscription.session_id);
            entry.subscribers.push(subscription);
            return Ok(());
        }
        let mut prs = self.prs();
        let entry = prs.get_mut(&key).expect("the entry was found a moment ago");
        entry
            .subscribers
            .retain(|s| s.session_id != subscription.session_id);
        entry.subscribers.push(subscription);
        Ok(())
    }

    /// Unsubscribe `session_id` from `repo#number`.
    pub fn unsubscribe(&self, session_id: &str, repo: &PrRepo, number: u64) {
        let mut prs = self.prs();
        if let Some(entry) = prs.get_mut(&(repo.clone(), number)) {
            entry.subscribers.retain(|s| s.session_id != session_id);
        }
        prs.retain(|_, entry| !entry.subscribers.is_empty());
    }

    /// Unsubscribe `session_id` from every PR.
    pub fn unsubscribe_session(&self, session_id: &str) {
        let mut prs = self.prs();
        for entry in prs.values_mut() {
            entry.subscribers.retain(|s| s.session_id != session_id);
        }
        prs.retain(|_, entry| !entry.subscribers.is_empty());
    }

    /// The repositories with at least one live subscriber — the ones the wiring keeps an inbox
    /// subscription open for — sorted.
    pub fn watched_repos(&self) -> Vec<PrRepo> {
        let mut repos: Vec<PrRepo> = self
            .prs()
            .keys()
            .filter_map(|(repo, _)| Some(repo.clone()))
            .collect();
        repos.sort();
        repos.dedup();
        repos
    }

    /// The PRs of `repo` with at least one subscriber: `(number, head SHA last seen)` sorted by
    /// number — what the wiring maps an inbox announcement of a `ChecksAt{sha}` row against, and
    /// what tells it a `PrForHead` row concerns a watched PR.
    pub fn watched_prs(&self, repo: &PrRepo) -> Vec<(u64, String)> {
        let mut prs: Vec<(u64, String)> = self
            .prs()
            .iter()
            .filter(|((r, _), _)| r == repo)
            .map(|((_, number), entry)| {
                (
                    *number,
                    entry
                        .snapshot
                        .as_ref()
                        .map_or(String::new(), |s| s.head_sha.clone()),
                )
            })
            .collect();
        prs.sort();
        prs
    }

    /// The inbox announced that `repo#number` changed: drop subscribers no longer live, and if any
    /// is left, read its snapshot, diff it and publish each change to each subscriber. A PR nobody
    /// subscribes to is not read. A read error is logged and keeps the last snapshot. Returns how
    /// many activities were published.
    pub async fn on_pr_changed(&self, repo: &PrRepo, number: u64, now_unix_ms: u64) -> usize {
        {
            let mut prs = self.prs();
            let Some(entry) = prs.get_mut(&(repo.clone(), number)) else {
                return 0;
            };
            entry.subscribers_live(self.liveness.as_ref());
            if entry.subscribers.is_empty() {
                prs.remove(&(repo.clone(), number));
                return 0;
            }
        }

        let after = match self.source.snapshot(repo, number).await {
            Ok(after) => after,
            Err(error) => {
                log::warn!(
                    target: "tddy_session_activity::pr_activity",
                    "PR {}/{}#{} could not be re-read, its last snapshot stands: {error}",
                    repo.owner, repo.name, number
                );
                return 0;
            }
        };

        let (changes, subscribers) = {
            let mut prs = self.prs();
            let Some(entry) = prs.get_mut(&(repo.clone(), number)) else {
                return 0;
            };
            let changes = match &entry.snapshot {
                Some(before) => pr_changes(Some(before), &after),
                // Nothing is subscribed that was not baselined — but a sweep between the two
                // locks could have emptied the entry, whose snapshot is then a fresh baseline.
                None => vec![],
            };
            if entry
                .snapshot
                .as_ref()
                .is_none_or(|before| *before != after)
            {
                entry.snapshot = Some(after.clone());
            }
            if after.settled() && entry.settled_at_unix_ms.is_none() {
                entry.settled_at_unix_ms = Some(now_unix_ms);
            } else if !after.settled() {
                entry.settled_at_unix_ms = None;
            }
            (changes, entry.subscribers.clone())
        };

        let mut published = 0;
        for change in &changes {
            let text = pr_activity_text(repo, &after, change);
            for subscriber in &subscribers {
                self.bus
                    .publish(pr_activity(subscriber, text.clone(), now_unix_ms))
                    .await;
                published += 1;
            }
        }
        published
    }

    /// Drop every subscriber no longer live and every PR merged or closed for more than
    /// [`SETTLED_WATCH`]; a PR left with no subscriber stops being watched and read.
    pub fn sweep(&self, now_unix_ms: u64) {
        let mut prs = self.prs();
        for entry in prs.values_mut() {
            entry.subscribers_live(self.liveness.as_ref());
        }
        prs.retain(|_, entry| {
            !entry.subscribers.is_empty()
                && entry.settled_at_unix_ms.is_none_or(|settled| {
                    now_unix_ms.saturating_sub(settled) <= SETTLED_WATCH.as_millis() as u64
                })
        });
    }

    /// The PRs `session_id` subscribes to, as `(repo, number)` sorted — what a sync reconciles
    /// against.
    pub fn subscriptions_of(&self, session_id: &str) -> Vec<(PrRepo, u64)> {
        let mut subscriptions: Vec<(PrRepo, u64)> = self
            .prs()
            .iter()
            .filter(|(_, entry)| entry.subscribers.iter().any(|s| s.session_id == session_id))
            .map(|((repo, number), _)| (repo.clone(), *number))
            .collect();
        subscriptions.sort();
        subscriptions
    }

    /// Make `session`'s subscriptions to `repo` the PRs `assigned` names — what the session's
    /// queue's items carry after an edit: every PR in `assigned` subscribed (a new one reads its
    /// baseline, a refusal logged and retried at the next sync), every other subscription of the
    /// session to this repo unsubscribed. Called by the `work_item_assign_pr` / unassign / item
    /// removal hooks.
    pub async fn sync_session(
        &self,
        os_user: &str,
        project_id: &str,
        session_id: &str,
        repo: &PrRepo,
        assigned: &[u64],
    ) {
        // The subscriptions the session holds for this repo now, before the sync.
        let held: Vec<u64> = {
            let prs = self.prs();
            prs.iter()
                .filter(|((r, _), entry)| {
                    r == repo && entry.subscribers.iter().any(|s| s.session_id == session_id)
                })
                .map(|((_, number), _)| *number)
                .collect()
        };

        for number in &held {
            if !assigned.contains(number) {
                self.unsubscribe(session_id, repo, *number);
            }
        }
        for number in assigned {
            if held.contains(number) {
                continue;
            }
            let subscription = PrSubscription {
                session_id: session_id.to_string(),
                os_user: os_user.to_string(),
                project_id: project_id.to_string(),
                repo: repo.clone(),
                number: *number,
            };
            if let Err(reason) = self.subscribe(subscription).await {
                log::warn!(
                    target: "tddy_session_activity::pr_activity",
                    "session {session_id} does not watch {}/{}#{}: {reason}",
                    repo.owner, repo.name, number
                );
            }
        }
    }
}

/// One PR change, as an activity of `subscriber`'s own session. Never a wake: `Activity` always —
/// the waker takes no PR event (operator decision, changeset 2026-11-30).
fn pr_activity(subscriber: &PrSubscription, text: String, at_unix_ms: u64) -> SessionNotification {
    SessionNotification {
        session_id: subscriber.session_id.clone(),
        os_user: subscriber.os_user.clone(),
        label: ACTIVITY_LABEL.to_string(),
        kind: SessionNotificationKind::Activity,
        source: SessionNotificationSource::GithubPr,
        text,
        agent: None,
        question: None,
        ended: None,
        activity_status: None,
        message: None,
        at_unix_ms,
    }
}
