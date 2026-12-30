//! The daemon's central watch over each project's remote trunk (`#orchestra` 5/9).
//!
//! Orchestrator-role sessions subscribe when they start or resume, and leave when they stop. One
//! [`TrunkPoller`] serves every subscriber of a project, so two orchestrators of one project cost
//! one conditional read per poll interval, not two. Each change it finds is published once per
//! subscriber as a [`SessionNotificationSource::TrunkCommit`] activity of **that subscriber's own
//! session** — the orchestrator's own activity, which it watches (a self-watch of kind
//! `trunk_commit`) and reads like any other.
//!
//! A subscriber the liveness port reports gone (stopped, ended, deleted) is dropped at the next
//! step, and a project with no subscriber left has its poller dropped: nothing polls for nobody.
//! [`TrunkWatcher::step`] holds no loop and no clock, so every rule is testable with a hand clock;
//! the daemon drives it from one task.
//!
//! [`SessionNotificationSource::TrunkCommit`]: tddy_daemon_kernel_api::api::session_notification::SessionNotificationSource::TrunkCommit

use std::collections::hash_map::Entry;
use std::collections::HashMap;
use std::sync::{Arc, Mutex};

use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_github_api::api::trunk_feed::{
    Conditional, RepoSlug, TrunkCommit, TrunkFeed, DEFAULT_POLL_INTERVAL_MS, ERROR_BACKOFF_MS,
    SWEEP_EVERY_MS,
};

use crate::session_notifications::SessionNotificationBus;

/// What one poll found.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrunkChange {
    /// New commits, oldest first.
    Landed(Vec<TrunkCommit>),
    /// The tip no longer descends from the one last seen: a force-push.
    Rewritten { from: String, to: TrunkCommit },
}

/// One poll's outcome: what changed, and when the next poll is due.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PollOutcome {
    pub changes: Vec<TrunkChange>,
    pub next_poll_at_unix_ms: u64,
}

/// One repository branch's polling state.
pub struct TrunkPoller {
    feed: std::sync::Arc<dyn TrunkFeed>,
    repo: RepoSlug,
    branch: String,
    etag: Option<String>,
    last_tip: Option<String>,
    last_unconditional_at: Option<u64>,
}

impl TrunkPoller {
    pub fn new(feed: std::sync::Arc<dyn TrunkFeed>, repo: RepoSlug, branch: String) -> Self {
        Self {
            feed,
            repo,
            branch,
            etag: None,
            last_tip: None,
            last_unconditional_at: None,
        }
    }

    /// Fold an answer (newest first) into the last tip seen and say what changed.
    ///
    /// A last tip missing from the answer's window is read as a rewrite; a burst of more commits
    /// than the window holds between two polls would read the same way.
    fn absorb(&mut self, newest_first: Vec<TrunkCommit>) -> Vec<TrunkChange> {
        let Some(tip) = newest_first.first().cloned() else {
            return vec![];
        };
        let previous = self.last_tip.replace(tip.sha.clone());
        let Some(previous) = previous else {
            return vec![];
        };
        if previous == tip.sha {
            return vec![];
        }
        match newest_first.iter().position(|c| c.sha == previous) {
            Some(i) => vec![TrunkChange::Landed(
                newest_first[..i].iter().rev().cloned().collect(),
            )],
            None => vec![TrunkChange::Rewritten {
                from: previous,
                to: tip,
            }],
        }
    }

    /// Poll once at `now_unix_ms` (call it no sooner than the last outcome's
    /// `next_poll_at_unix_ms`).
    pub async fn poll(&mut self, now_unix_ms: u64) -> PollOutcome {
        let sweep = self
            .last_unconditional_at
            .is_none_or(|at| now_unix_ms.saturating_sub(at) >= SWEEP_EVERY_MS);
        let etag = if sweep { None } else { self.etag.clone() };
        if sweep {
            self.last_unconditional_at = Some(now_unix_ms);
        }
        let answer = self
            .feed
            .newest_commits(&self.repo, &self.branch, etag.as_deref())
            .await;
        let (changes, wait_ms) = match answer {
            Err(e) => {
                log::warn!(
                    "trunk poll of {}/{} failed: {e}",
                    self.repo.owner,
                    self.repo.name
                );
                (vec![], ERROR_BACKOFF_MS)
            }
            Ok(Conditional::NotModified { poll_interval_ms }) => {
                (vec![], poll_interval_ms.unwrap_or(DEFAULT_POLL_INTERVAL_MS))
            }
            Ok(Conditional::Modified {
                value,
                etag,
                poll_interval_ms,
            }) => {
                self.etag = etag;
                let changes = self.absorb(value);
                (
                    changes,
                    poll_interval_ms.unwrap_or(DEFAULT_POLL_INTERVAL_MS),
                )
            }
        };
        PollOutcome {
            changes,
            next_poll_at_unix_ms: now_unix_ms + wait_ms,
        }
    }
}

/// One orchestrator subscribed to its project's trunk.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TrunkSubscription {
    pub project_id: String,
    pub os_user: String,
    pub session_id: String,
    /// The GitHub user who started or resumed the session, whose vault holds the project's
    /// GitHub account; `None` when the caller's token named nobody. Kept with the subscription,
    /// so it goes when the subscription does.
    pub github_subject: Option<String>,
}

/// A project's trunk poller, built for its first subscriber: the project's repository read through
/// the transport its GitHub setting names (the host's `gh`, or its GitHub account's token).
pub trait TrunkSource: Send + Sync {
    /// The poller of `subscription`'s project, and the trunk ref it reports (`origin/main`). An
    /// error names why the project's trunk cannot be watched (no GitHub remote, no identity).
    fn poller_for(&self, subscription: &TrunkSubscription)
        -> Result<(TrunkPoller, String), String>;
}

/// Whether a subscribed session is still running.
pub trait SubscriberLiveness: Send + Sync {
    fn is_live(&self, session_id: &str) -> bool;
}

/// The label a trunk activity carries: it belongs to the orchestrator, not to a repository.
const ACTIVITY_LABEL: &str = "orchestrator";

fn short(sha: &str) -> &str {
    sha.get(..7).unwrap_or(sha)
}

/// The lines a change becomes, one activity each: per landed commit, the trunk ref, the commit and
/// its subject; for a rewrite, the trunk ref and the old and new tips.
pub fn trunk_activity_text(trunk_ref: &str, change: &TrunkChange) -> Vec<String> {
    match change {
        TrunkChange::Landed(commits) => commits
            .iter()
            .map(|c| {
                format!(
                    "{trunk_ref}: {} {} ({})",
                    short(&c.sha),
                    c.subject,
                    c.author
                )
            })
            .collect(),
        TrunkChange::Rewritten { from, to } => vec![format!(
            "{trunk_ref} was rewritten: {} -> {} {} ({})",
            short(from),
            short(&to.sha),
            to.subject,
            to.author
        )],
    }
}

struct ProjectPoller {
    /// Taken out while a poll is awaited, so no lock is held across it.
    poller: Option<TrunkPoller>,
    trunk_ref: String,
    next_due_unix_ms: u64,
    subscribers: Vec<TrunkSubscription>,
}

/// The central trunk watch.
pub struct TrunkWatcher {
    source: Arc<dyn TrunkSource>,
    liveness: Arc<dyn SubscriberLiveness>,
    bus: Arc<SessionNotificationBus>,
    projects: Mutex<HashMap<String, ProjectPoller>>,
}

impl TrunkWatcher {
    pub fn new(
        source: Arc<dyn TrunkSource>,
        liveness: Arc<dyn SubscriberLiveness>,
        bus: Arc<SessionNotificationBus>,
    ) -> Self {
        Self {
            source,
            liveness,
            bus,
            projects: Mutex::new(HashMap::new()),
        }
    }

    fn projects(&self) -> std::sync::MutexGuard<'_, HashMap<String, ProjectPoller>> {
        self.projects.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Subscribe an orchestrator; a project's first subscriber builds its poller. An error names why
    /// the project's trunk cannot be watched; the session runs on without it.
    pub fn subscribe(&self, subscription: TrunkSubscription) -> Result<(), String> {
        let mut projects = self.projects();
        let project = match projects.entry(subscription.project_id.clone()) {
            Entry::Occupied(project) => project.into_mut(),
            Entry::Vacant(slot) => {
                let (poller, trunk_ref) = self.source.poller_for(&subscription)?;
                slot.insert(ProjectPoller {
                    poller: Some(poller),
                    trunk_ref,
                    next_due_unix_ms: 0,
                    subscribers: Vec::new(),
                })
            }
        };
        project
            .subscribers
            .retain(|s| s.session_id != subscription.session_id);
        project.subscribers.push(subscription);
        Ok(())
    }

    /// Unsubscribe a session; its project's last subscriber leaving drops the poller.
    pub fn unsubscribe(&self, session_id: &str) {
        let mut projects = self.projects();
        for project in projects.values_mut() {
            project.subscribers.retain(|s| s.session_id != session_id);
        }
        projects.retain(|_, p| !p.subscribers.is_empty());
    }

    /// The projects a poller runs for, sorted.
    pub fn live_pollers(&self) -> Vec<String> {
        let mut ids: Vec<String> = self.projects().keys().cloned().collect();
        ids.sort();
        ids
    }

    /// Drop subscribers that are no longer live (and pollers left with none), then poll every
    /// poller due at `now_unix_ms` and publish what each found to each of its subscribers. Returns
    /// the earliest time a poller is next due, or `None` when no poller is left.
    pub async fn step(&self, now_unix_ms: u64) -> Option<u64> {
        for (project_id, mut poller) in self.sweep_and_take_due(now_unix_ms) {
            let outcome = poller.poll(now_unix_ms).await;
            let Some((trunk_ref, subscribers)) =
                self.put_back(&project_id, poller, outcome.next_poll_at_unix_ms)
            else {
                continue;
            };
            let texts = outcome
                .changes
                .iter()
                .flat_map(|change| trunk_activity_text(&trunk_ref, change));
            for text in texts {
                for subscriber in &subscribers {
                    self.bus
                        .publish(trunk_activity(subscriber, text.clone(), now_unix_ms))
                        .await;
                }
            }
        }
        self.projects().values().map(|p| p.next_due_unix_ms).min()
    }

    /// Drop the subscribers no longer live and the pollers left with none, then take out every
    /// poller due at `now_unix_ms`, so no lock is held while it polls.
    fn sweep_and_take_due(&self, now_unix_ms: u64) -> Vec<(String, TrunkPoller)> {
        let mut projects = self.projects();
        for project in projects.values_mut() {
            project
                .subscribers
                .retain(|s| self.liveness.is_live(&s.session_id));
        }
        projects.retain(|_, p| !p.subscribers.is_empty());
        projects
            .iter_mut()
            .filter(|(_, p)| p.next_due_unix_ms <= now_unix_ms)
            .filter_map(|(id, p)| Some((id.clone(), p.poller.take()?)))
            .collect()
    }

    /// Return a polled poller to its project, due next at `next_due_unix_ms`, and answer the
    /// project's trunk ref and subscribers — or `None` when the project lost its last subscriber
    /// while the poll was awaited.
    fn put_back(
        &self,
        project_id: &str,
        poller: TrunkPoller,
        next_due_unix_ms: u64,
    ) -> Option<(String, Vec<TrunkSubscription>)> {
        let mut projects = self.projects();
        let project = projects.get_mut(project_id)?;
        project.poller = Some(poller);
        project.next_due_unix_ms = next_due_unix_ms;
        Some((project.trunk_ref.clone(), project.subscribers.clone()))
    }
}

/// One line of a trunk change, as an activity of `subscriber`'s own session.
fn trunk_activity(
    subscriber: &TrunkSubscription,
    text: String,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: subscriber.session_id.clone(),
        os_user: subscriber.os_user.clone(),
        label: ACTIVITY_LABEL.to_string(),
        kind: SessionNotificationKind::Activity,
        source: SessionNotificationSource::TrunkCommit,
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
