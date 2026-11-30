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

impl SessionWatchStore {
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
        let _ = (owner, wait_id, scope, deadline_unix_ms, now_unix_ms);
        todo!("register_wait")
    }

    /// `owner`'s pending waits at `now_unix_ms`, oldest first.
    pub fn pending_waits_of(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<PendingWait> {
        let _ = (owner, now_unix_ms);
        todo!("pending_waits_of")
    }

    /// Every pending wait in `project_id` at `now_unix_ms`, oldest first — the operator's view.
    pub fn pending_waits_in_project(&self, project_id: &str, now_unix_ms: u64) -> Vec<PendingWait> {
        let _ = (project_id, now_unix_ms);
        todo!("pending_waits_in_project")
    }

    /// The agent stops its own wait `wait_id`: ended with [`WaitStopCause::StoppedByAgent`].
    pub fn stop_own_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal> {
        let _ = (owner, wait_id, now_unix_ms);
        todo!("stop_own_wait")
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
        let _ = (project_id, wait_id, os_user, now_unix_ms);
        todo!("cancel_wait")
    }

    /// How wait `wait_id` ended, once it has — what its held call answers. A wait past its
    /// deadline at `now_unix_ms` has ended [`WaitStopCause::TimedOut`]; a pending one has not.
    pub fn wait_stop_cause(&self, wait_id: &str, now_unix_ms: u64) -> Option<WaitStopCause> {
        let _ = (wait_id, now_unix_ms);
        todo!("wait_stop_cause")
    }

    /// A receiver that changes when wait `wait_id` ends, so a held call returns at once on a
    /// cancel rather than at its timeout.
    pub fn watch_wait_stop(
        &self,
        wait_id: &str,
    ) -> tokio::sync::watch::Receiver<Option<WaitStopCause>> {
        let _ = wait_id;
        todo!("watch_wait_stop")
    }
}
