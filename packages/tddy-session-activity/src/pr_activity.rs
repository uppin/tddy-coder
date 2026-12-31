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

mod changes;
pub use changes::{
    pr_activity_text, pr_changes, ChecksState, PrChange, PrSnapshot, PrState, PrSubscription,
};
use tddy_session_activity_rules::pull_requests::PrRepo;

use std::collections::HashMap;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;

use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};

use crate::api::pull_request_watch::PullRequestWatch;
use crate::session_notifications::SessionNotificationBus;
pub use crate::trunk_watch::SubscriberLiveness;

/// How long a PR stays watched after it merged or closed. A PR settled for more than this is
/// dropped at the next sweep; one settled less than this is still watched.
pub const SETTLED_WATCH: Duration = Duration::from_secs(24 * 60 * 60);

/// The label a PR activity carries: it belongs to the subscriber, not to a repository — the same
/// label a trunk activity carries.
const ACTIVITY_LABEL: &str = "orchestrator";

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
        let mut repos: Vec<PrRepo> = self.prs().keys().map(|(repo, _)| repo.clone()).collect();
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

#[async_trait]
impl PullRequestWatch for PrWatcher {
    fn subscriptions_of(&self, session_id: &str) -> Vec<(PrRepo, u64)> {
        PrWatcher::subscriptions_of(self, session_id)
    }

    async fn sync_session(
        &self,
        os_user: &str,
        project_id: &str,
        session_id: &str,
        repo: &PrRepo,
        assigned: &[u64],
    ) {
        PrWatcher::sync_session(self, os_user, project_id, session_id, repo, assigned).await;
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
        activity: None,
        at_unix_ms,
        captured: None,
        passphrase: None,
    }
}
