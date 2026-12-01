//! Pending waits: every `WaitSessionWatchEvents` stream an orchestrator holds open, kept so the
//! agent can list its own, the operator can see and cancel them, and no wait silently takes over
//! another's watch.
//!
//! A **wait** is one stream (its id is the `stream_id` the stream's first call was answered). It
//! covers the watches its calls name, narrowed by the call's `session_ids` and `kinds`, from the
//! time its first call arrived until its current call's deadline. A wait ends with a cause —
//! [`WaitStopCause`] — that its held call answers, so an agent never mistakes a user's cancel for a
//! timeout or an error.
//!
//! **Takeover is replace-with-notice:** a wait over a watch another live wait of the same owner
//! holds stops that wait with [`WaitStopCause::Replaced`] and names it in
//! [`WaitRegistration::replaced`].
//!
//! The registry is per daemon and in memory, like the stream leases: a daemon restart ends every
//! wait. A cross-host wait is the watcher's — it is listed on the daemon the orchestrator calls.
//!
//! Feature: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md

use std::collections::HashMap;

use super::{SessionWatchStore, WatchKind, WatchOwner};

/// What one wait covers: the watches its call named and the call's pick.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct WaitScope {
    pub watch_ids: Vec<String>,
    /// The sessions the call picked; every session the watches cover when empty.
    pub session_ids: Vec<String>,
    /// The kinds the call picked; every kind the watches match when empty.
    pub kinds: Vec<WatchKind>,
}

/// One pending wait, as `ListSessionWaits` and the operator's indicator show it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PendingWait {
    pub wait_id: String,
    pub owner: WatchOwner,
    pub scope: WaitScope,
    pub started_at_unix_ms: u64,
    pub deadline_unix_ms: u64,
}

/// Why a wait ended — the cause its held call answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitStopCause {
    /// The operator cancelled it from the web.
    CancelledByUser { os_user: String },
    /// The agent stopped it (`StopSessionWait`).
    StoppedByAgent,
    /// Its deadline passed with nothing to hand.
    TimedOut,
    /// A newer wait of the same owner took over one of its watches.
    Replaced { by_wait_id: String },
}

/// A wait a registration stopped because it took over one of its watches.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ReplacedWait {
    pub wait_id: String,
    /// The watches the new wait took from it.
    pub watch_ids: Vec<String>,
}

/// What registering a wait answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitRegistration {
    pub wait: PendingWait,
    pub replaced: Vec<ReplacedWait>,
    /// The ids of the owner's other pending waits, after the registration.
    pub other_wait_ids: Vec<String>,
}

/// What stopping a wait answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WaitStopped {
    pub wait_id: String,
    pub cause: WaitStopCause,
    /// The ids of the owner's pending waits left after the stop.
    pub other_wait_ids: Vec<String>,
}

/// Why a stop was refused.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum WaitStopRefusal {
    /// No pending wait of this caller (or, for the operator, of this project) has that id.
    NoSuchWait { wait_id: String },
}

impl std::fmt::Display for WaitStopRefusal {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            WaitStopRefusal::NoSuchWait { wait_id } => write!(
                f,
                "no pending wait {wait_id} to stop: list your waits with ListSessionWaits"
            ),
        }
    }
}

/// One wait the registry keeps, with the end its held call is told about.
#[derive(Debug)]
pub(crate) struct WaitEntry {
    wait: PendingWait,
    /// `None` while the wait is pending; its cause from the moment it ended — what
    /// [`SessionWatchStore::watch_wait_stop`] hands a held call.
    stop: tokio::sync::watch::Sender<Option<WaitStopCause>>,
    /// When the wait ended, and why — kept for one lease grace so the late call of a replaced or
    /// cancelled stream answers the cause rather than nothing.
    ended: Option<Ended>,
}

#[derive(Debug)]
struct Ended {
    cause: WaitStopCause,
    at_unix_ms: u64,
}

/// Every wait on this host, in memory only.
#[derive(Default)]
pub(crate) struct WaitRegistry {
    by_wait_id: HashMap<String, WaitEntry>,
}

/// Whether `wait` is still pending at `now_unix_ms`: a wait past its deadline has ended
/// [`WaitStopCause::TimedOut`] — lazily, as nothing ticks the registry.
fn is_pending(wait: &PendingWait, now_unix_ms: u64) -> bool {
    wait.deadline_unix_ms > now_unix_ms
}

/// `waits` oldest first — the order listings answer in.
fn oldest_first(waits: &mut [PendingWait]) {
    waits.sort_by(|a, b| {
        (a.started_at_unix_ms, &a.wait_id).cmp(&(b.started_at_unix_ms, &b.wait_id))
    });
}

/// The watches of `scope` that `other`'s scope also holds, in `scope`'s order.
fn watches_taken(scope: &WaitScope, other: &WaitScope) -> Vec<String> {
    scope
        .watch_ids
        .iter()
        .filter(|watch_id| other.watch_ids.contains(watch_id))
        .cloned()
        .collect()
}

impl WaitRegistry {
    /// The entries still pending at `now_unix_ms`.
    fn pending_at(&self, now_unix_ms: u64) -> Vec<&WaitEntry> {
        self.by_wait_id
            .values()
            .filter(|entry| entry.ended.is_none() && is_pending(&entry.wait, now_unix_ms))
            .collect()
    }

    /// End `wait_id` with `cause`, telling its held call.
    fn end(&mut self, wait_id: &str, cause: WaitStopCause, now_unix_ms: u64) {
        let Some(entry) = self.by_wait_id.get_mut(wait_id) else {
            return;
        };
        entry.ended = Some(Ended {
            cause: cause.clone(),
            at_unix_ms: now_unix_ms,
        });
        entry.stop.send_replace(Some(cause));
    }
}

impl SessionWatchStore {
    /// How long an ended wait keeps its cause: the stream lease grace, the same window a late
    /// stream call can still arrive within.
    fn ended_cause_grace_ms(&self) -> u64 {
        u64::try_from(self.stream_lease_grace.as_millis()).unwrap_or(u64::MAX)
    }

    /// Record that `owner`'s stream `wait_id` is waiting on `scope` until `deadline_unix_ms`:
    /// a new wait, or the same wait's next call (which keeps its start time and moves its
    /// deadline). Stops, with [`WaitStopCause::Replaced`], any other wait of `owner` holding one of
    /// `scope.watch_ids`.
    pub fn register_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        scope: WaitScope,
        deadline_unix_ms: u64,
        now_unix_ms: u64,
    ) -> WaitRegistration {
        let mut registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        // Ended waits past their grace are forgotten: their late call can no longer arrive.
        let grace_ms = self.ended_cause_grace_ms();
        registry.by_wait_id.retain(|_, entry| match &entry.ended {
            Some(ended) => now_unix_ms < ended.at_unix_ms.saturating_add(grace_ms),
            None => true,
        });

        // Take over: every other pending wait of this owner holding one of the named watches ends
        // as replaced, naming the watches the new wait took.
        let to_replace = registry
            .pending_at(now_unix_ms)
            .into_iter()
            .filter(|entry| &entry.wait.owner == owner && entry.wait.wait_id != wait_id)
            .map(|entry| {
                (
                    entry.wait.wait_id.clone(),
                    watches_taken(&scope, &entry.wait.scope),
                )
            })
            .filter(|(_, watch_ids)| !watch_ids.is_empty())
            .collect::<Vec<_>>();
        for (old_wait_id, _) in &to_replace {
            registry.end(
                old_wait_id,
                WaitStopCause::Replaced {
                    by_wait_id: wait_id.to_string(),
                },
                now_unix_ms,
            );
        }
        let replaced = to_replace
            .into_iter()
            .map(|(wait_id, watch_ids)| ReplacedWait { wait_id, watch_ids })
            .collect::<Vec<_>>();

        // A wait's next call keeps its start — even a call that revives an ended one, so the
        // indicator keeps saying since when the stream has been waiting.
        let started_at_unix_ms = registry
            .by_wait_id
            .get(wait_id)
            .map(|entry| entry.wait.started_at_unix_ms)
            .unwrap_or(now_unix_ms);
        let wait = PendingWait {
            wait_id: wait_id.to_string(),
            owner: owner.clone(),
            scope,
            started_at_unix_ms,
            deadline_unix_ms,
        };
        match registry.by_wait_id.get_mut(wait_id) {
            Some(entry) => {
                entry.wait = wait.clone();
                entry.ended = None;
                entry.stop.send_replace(None);
            }
            None => {
                let (stop, _) = tokio::sync::watch::channel(None);
                registry.by_wait_id.insert(
                    wait_id.to_string(),
                    WaitEntry {
                        wait: wait.clone(),
                        stop,
                        ended: None,
                    },
                );
            }
        }

        let other_wait_ids = {
            let mut others = registry
                .pending_at(now_unix_ms)
                .into_iter()
                .filter(|entry| &entry.wait.owner == owner && entry.wait.wait_id != wait_id)
                .map(|entry| entry.wait.clone())
                .collect::<Vec<_>>();
            oldest_first(&mut others);
            others.into_iter().map(|wait| wait.wait_id).collect()
        };
        WaitRegistration {
            wait,
            replaced,
            other_wait_ids,
        }
    }

    /// `owner`'s pending waits at `now_unix_ms`, oldest first.
    pub fn pending_waits_of(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<PendingWait> {
        let registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut waits = registry
            .pending_at(now_unix_ms)
            .into_iter()
            .filter(|entry| &entry.wait.owner == owner)
            .map(|entry| entry.wait.clone())
            .collect::<Vec<_>>();
        oldest_first(&mut waits);
        waits
    }

    /// Every pending wait in `project_id` at `now_unix_ms`, oldest first — the operator's view.
    pub fn pending_waits_in_project(&self, project_id: &str, now_unix_ms: u64) -> Vec<PendingWait> {
        let registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let mut waits = registry
            .pending_at(now_unix_ms)
            .into_iter()
            .filter(|entry| entry.wait.owner.project_id == project_id)
            .map(|entry| entry.wait.clone())
            .collect::<Vec<_>>();
        oldest_first(&mut waits);
        waits
    }

    /// The agent stops its own wait `wait_id`: ended with [`WaitStopCause::StoppedByAgent`].
    pub fn stop_own_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal> {
        let mut registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let owns = registry
            .pending_at(now_unix_ms)
            .into_iter()
            .any(|entry| &entry.wait.owner == owner && entry.wait.wait_id == wait_id);
        if !owns {
            return Err(WaitStopRefusal::NoSuchWait {
                wait_id: wait_id.to_string(),
            });
        }
        registry.end(wait_id, WaitStopCause::StoppedByAgent, now_unix_ms);
        Ok(WaitStopped {
            wait_id: wait_id.to_string(),
            cause: WaitStopCause::StoppedByAgent,
            other_wait_ids: Self::other_wait_ids_of(&mut registry, owner, wait_id, now_unix_ms),
        })
    }

    /// The operator `os_user` cancels wait `wait_id` of `project_id`: ended with
    /// [`WaitStopCause::CancelledByUser`].
    pub fn cancel_wait(
        &self,
        project_id: &str,
        wait_id: &str,
        os_user: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal> {
        let mut registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let pending = registry
            .pending_at(now_unix_ms)
            .into_iter()
            .find(|entry| {
                entry.wait.owner.project_id == project_id && entry.wait.wait_id == wait_id
            })
            .map(|entry| entry.wait.owner.clone());
        let Some(owner) = pending else {
            return Err(WaitStopRefusal::NoSuchWait {
                wait_id: wait_id.to_string(),
            });
        };
        let cause = WaitStopCause::CancelledByUser {
            os_user: os_user.to_string(),
        };
        registry.end(wait_id, cause.clone(), now_unix_ms);
        Ok(WaitStopped {
            wait_id: wait_id.to_string(),
            cause,
            other_wait_ids: Self::other_wait_ids_of(&mut registry, &owner, wait_id, now_unix_ms),
        })
    }

    /// The ids of `owner`'s pending waits left besides `wait_id`, oldest first.
    fn other_wait_ids_of(
        registry: &mut WaitRegistry,
        owner: &WatchOwner,
        wait_id: &str,
        now_unix_ms: u64,
    ) -> Vec<String> {
        let mut others = registry
            .pending_at(now_unix_ms)
            .into_iter()
            .filter(|entry| &entry.wait.owner == owner && entry.wait.wait_id != wait_id)
            .map(|entry| entry.wait.clone())
            .collect::<Vec<_>>();
        oldest_first(&mut others);
        others.into_iter().map(|wait| wait.wait_id).collect()
    }

    /// How wait `wait_id` ended, once it has — what its held call answers. A wait past its
    /// deadline at `now_unix_ms` has ended [`WaitStopCause::TimedOut`]; a pending one has not.
    pub fn wait_stop_cause(&self, wait_id: &str, now_unix_ms: u64) -> Option<WaitStopCause> {
        let registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        let entry = registry.by_wait_id.get(wait_id)?;
        match &entry.ended {
            Some(ended) => {
                let grace_ms = self.ended_cause_grace_ms();
                (now_unix_ms < ended.at_unix_ms.saturating_add(grace_ms))
                    .then(|| ended.cause.clone())
            }
            None => (!is_pending(&entry.wait, now_unix_ms)).then_some(WaitStopCause::TimedOut),
        }
    }

    /// A receiver that changes when wait `wait_id` ends, so a held call returns at once on a
    /// cancel rather than at its timeout. A wait that is not (yet) registered hands a receiver
    /// that never changes: its registration will be this call's own.
    pub fn watch_wait_stop(
        &self,
        wait_id: &str,
    ) -> tokio::sync::watch::Receiver<Option<WaitStopCause>> {
        let registry = self
            .waits
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner);
        match registry.by_wait_id.get(wait_id) {
            Some(entry) => entry.stop.subscribe(),
            None => tokio::sync::watch::channel(None).1,
        }
    }
}
