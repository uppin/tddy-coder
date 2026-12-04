//! `host` activities: what changed for a host on a session's roster, as one-line notifications to
//! the roster's owner (its own activity). Derived from successive roster views (so a change made
//! in Coder's own UI is seen on the next poll) and from start/stop task endings.
//!
//! Text forms: `host <label> (<kind>) shutdown scheduled for 18:30`, `… shutdown extended to 18:30
//! (was 17:30)`, `… shutdown cancelled (was 17:30)`, `… added to the roster`, `… started`, `…
//! stopped`, `… unreachable: <reason>`, `… reachable again after 3m`, `… start task <id> finished
//! (exit 0)`, `… stop task <id> failed: <message>` (times in UTC, `HH:MM`).
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-04-host-roster-host-activities.md

use std::collections::BTreeMap;
use std::sync::Arc;

use tddy_daemon_kernel::session_notification::SessionNotification;
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tddy_task::TaskRegistry;

use crate::model::RosterHostView;
use crate::roster::HostRoster;

/// How long a host must stay unreachable before `unreachable` is told (as `codebase_connection`).
pub const DEFAULT_UNREACHABLE_DEBOUNCE_MS: u64 = 15_000;

/// The host an event is about.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostRef {
    pub host_id: String,
    pub label: String,
    /// `daemon`, `ssh`, `coder`, `vm`.
    pub kind: String,
}

/// One change of a roster host.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostEvent {
    /// A deadline appeared, or moved earlier (`previous_unix_ms` then names the old one).
    ShutdownScheduled {
        host: HostRef,
        at_unix_ms: u64,
        previous_unix_ms: Option<u64>,
    },
    ShutdownExtended {
        host: HostRef,
        at_unix_ms: u64,
        previous_unix_ms: u64,
    },
    ShutdownCancelled {
        host: HostRef,
        previous_unix_ms: u64,
    },
    AddedManually {
        host: HostRef,
    },
    Started {
        host: HostRef,
    },
    Stopped {
        host: HostRef,
    },
    Unreachable {
        host: HostRef,
        reason: String,
    },
    Reachable {
        host: HostRef,
        away_ms: u64,
    },
    LifecycleTaskFinished {
        host: HostRef,
        task_id: String,
        kind: String,
        exit_code: i32,
    },
    LifecycleTaskFailed {
        host: HostRef,
        task_id: String,
        kind: String,
        message: String,
    },
}

/// The one-line text of `event`.
pub fn host_event_text(event: &HostEvent) -> String {
    let _ = event;
    todo!("TODO(host-activities): implement")
}

/// Who a roster belongs to, for the notification's `os_user` and `label`.
pub trait SessionOwners: Send + Sync {
    /// The owner's OS user and the session's display label.
    fn owner_of(&self, session_id: &str) -> Option<(String, String)>;
}

/// `event` as the `host` notification of the roster owner `session_id`.
pub fn host_activity(
    session_id: &str,
    os_user: &str,
    label: &str,
    event: &HostEvent,
    at_unix_ms: u64,
) -> SessionNotification {
    let _ = (session_id, os_user, label, event, at_unix_ms);
    todo!("TODO(host-activities): implement")
}

/// When each host was first seen unreachable, so one `unreachable` is told per outage, after the debounce.
#[derive(Debug, Clone, Default)]
pub struct UnreachableDebounce {
    since: BTreeMap<String, u64>,
    told: BTreeMap<String, bool>,
    debounce_ms: u64,
}

impl UnreachableDebounce {
    pub fn new(debounce_ms: u64) -> Self {
        Self {
            since: BTreeMap::new(),
            told: BTreeMap::new(),
            debounce_ms,
        }
    }
}

/// The events between two views of one roster (lifecycle-task endings are not in views).
pub fn diff_roster_views(
    previous: &[RosterHostView],
    current: &[RosterHostView],
    now_unix_ms: u64,
    debounce: &mut UnreachableDebounce,
) -> Vec<HostEvent> {
    let _ = (
        previous,
        current,
        now_unix_ms,
        &debounce.since,
        &debounce.told,
        debounce.debounce_ms,
    );
    todo!("TODO(host-activities): implement")
}

/// Publishes the `host` activities of every roster's updates and of start/stop task endings.
pub struct HostActivityPublisher {
    roster: Arc<HostRoster>,
    tasks: TaskRegistry,
    bus: Arc<SessionNotificationBus>,
    owners: Arc<dyn SessionOwners>,
}

impl HostActivityPublisher {
    pub fn new(
        roster: Arc<HostRoster>,
        tasks: TaskRegistry,
        bus: Arc<SessionNotificationBus>,
        owners: Arc<dyn SessionOwners>,
    ) -> Self {
        Self {
            roster,
            tasks,
            bus,
            owners,
        }
    }

    /// Follow the roster's updates and the registry's task endings until the returned task is aborted.
    pub fn spawn(self) -> tokio::task::JoinHandle<()> {
        let _ = (&self.roster, &self.tasks, &self.bus, &self.owners);
        todo!("TODO(host-activities): implement")
    }
}
