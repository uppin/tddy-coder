//! The values of an orchestrator's pending waits: what a wait covers, how one is listed, and why
//! it ended or could not be stopped. The registry that keeps them stays in the implementation.
//!
//! Feature: docs/dev/1-WIP/2026-11-30-visible-cancellable-waits.md

use crate::api::session_watches::{WatchKind, WatchOwner};

/// The pending waits of this host's orchestrators, as their tools and the operator see them.
pub trait SessionWaits: Send + Sync {
    /// Register `owner`'s wait `wait_id`, replacing the waits whose watches it takes over.
    fn register_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        scope: WaitScope,
        deadline_unix_ms: u64,
        now_unix_ms: u64,
    ) -> WaitRegistration;

    /// `owner`'s pending waits.
    fn pending_waits_of(&self, owner: &WatchOwner, now_unix_ms: u64) -> Vec<PendingWait>;

    /// The pending waits of `project_id`.
    fn pending_waits_in_project(&self, project_id: &str, now_unix_ms: u64) -> Vec<PendingWait>;

    /// Stop `owner`'s own wait `wait_id`.
    fn stop_own_wait(
        &self,
        owner: &WatchOwner,
        wait_id: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal>;

    /// Cancel `project_id`'s wait `wait_id` for the operator `os_user`.
    fn cancel_wait(
        &self,
        project_id: &str,
        wait_id: &str,
        os_user: &str,
        now_unix_ms: u64,
    ) -> Result<WaitStopped, WaitStopRefusal>;

    /// Follow why `wait_id` ends: `None` until it does.
    fn watch_wait_stop(&self, wait_id: &str)
        -> tokio::sync::watch::Receiver<Option<WaitStopCause>>;
}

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
