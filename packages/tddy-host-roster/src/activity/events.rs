use std::collections::{BTreeMap, HashSet};
use tddy_daemon_kernel_api::api::session_notification::{
    SessionNotification, SessionNotificationKind, SessionNotificationSource,
};
use tddy_host_roster_api::api::roster_values::{Reachability, RosterHostKind, RosterHostView};
use tddy_host_service_api::api::host_lifecycle::HostPower;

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
        /// The task's operation: `start` or `stop`.
        kind: String,
        exit_code: i32,
    },
    LifecycleTaskFailed {
        host: HostRef,
        task_id: String,
        /// The task's operation: `start` or `stop`.
        kind: String,
        message: String,
    },
}

/// The one-line text of `event`.
pub fn host_event_text(event: &HostEvent) -> String {
    match event {
        HostEvent::ShutdownScheduled {
            host,
            at_unix_ms,
            previous_unix_ms: _,
        } => format!(
            "host {} ({}) shutdown scheduled for {}",
            host.label,
            host.kind,
            utc_hh_mm(*at_unix_ms)
        ),
        HostEvent::ShutdownExtended {
            host,
            at_unix_ms,
            previous_unix_ms,
        } => format!(
            "host {} ({}) shutdown extended to {} (was {})",
            host.label,
            host.kind,
            utc_hh_mm(*at_unix_ms),
            utc_hh_mm(*previous_unix_ms)
        ),
        HostEvent::ShutdownCancelled {
            host,
            previous_unix_ms,
        } => format!(
            "host {} ({}) shutdown cancelled (was {})",
            host.label,
            host.kind,
            utc_hh_mm(*previous_unix_ms)
        ),
        HostEvent::AddedManually { host } => {
            format!("host {} ({}) added to the roster", host.label, host.kind)
        }
        HostEvent::Started { host } => format!("host {} ({}) started", host.label, host.kind),
        HostEvent::Stopped { host } => format!("host {} ({}) stopped", host.label, host.kind),
        HostEvent::Unreachable { host, reason } => format!(
            "host {} ({}) unreachable: {}",
            host.label, host.kind, reason
        ),
        HostEvent::Reachable { host, away_ms } => format!(
            "host {} ({}) reachable again after {}",
            host.label,
            host.kind,
            human_duration(*away_ms)
        ),
        HostEvent::LifecycleTaskFinished {
            host,
            task_id,
            kind,
            exit_code,
        } => format!(
            "host {} ({}) {kind} task {task_id} finished (exit {exit_code})",
            host.label, host.kind
        ),
        HostEvent::LifecycleTaskFailed {
            host,
            task_id,
            kind,
            message,
        } => format!(
            "host {} ({}) {kind} task {task_id} failed: {message}",
            host.label, host.kind
        ),
    }
}

/// `at_unix_ms` as UTC `HH:MM` — UTC keeps an operator-facing time unambiguous across time zones.
fn utc_hh_mm(at_unix_ms: u64) -> String {
    let seconds_of_day = (at_unix_ms / 1000) % 86_400;
    format!(
        "{:02}:{:02}",
        seconds_of_day / 3600,
        seconds_of_day % 3600 / 60
    )
}

/// `away_ms` as an operator reads a stopwatch: `45s`, `3m`, `2m 05s`, `1h 02m 05s`.
fn human_duration(away_ms: u64) -> String {
    let seconds = away_ms / 1000;
    let (hours, rest) = (seconds / 3600, seconds % 3600);
    let (minutes, secs) = (rest / 60, rest % 60);
    match (hours, minutes, secs) {
        (0, 0, s) => format!("{s}s"),
        (0, m, 0) => format!("{m}m"),
        (0, m, s) => format!("{m}m {s:02}s"),
        (h, m, 0) => format!("{h}h {m:02}m"),
        (h, m, s) => format!("{h}h {m:02}m {s:02}s"),
    }
}

/// `event` as the `host` notification of the roster owner `session_id`.
///
/// The notification is the owner's own activity (`SessionNotificationSource::Host`), so the
/// owner's self-watch on `host` hears it. Its kind is `Activity`: a host change reports progress,
/// it does not say the session is blocked on the operator.
pub fn host_activity(
    session_id: &str,
    os_user: &str,
    label: &str,
    event: &HostEvent,
    at_unix_ms: u64,
) -> SessionNotification {
    SessionNotification {
        session_id: session_id.to_string(),
        os_user: os_user.to_string(),
        label: label.to_string(),
        kind: SessionNotificationKind::Activity,
        source: SessionNotificationSource::Host,
        text: host_event_text(event),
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

    /// The moment the host's current outage began, recording `now_unix_ms` when it had none yet —
    /// the earliest sight of an outage wins, so its length is measured from then.
    fn outage_since(&mut self, host_id: &str, now_unix_ms: u64) -> u64 {
        *self.since.entry(host_id.to_string()).or_insert(now_unix_ms)
    }

    /// Whether the outage that began at `since_unix_ms` is due to be told; marks it told when it is.
    fn outage_due(&mut self, host_id: &str, since_unix_ms: u64, now_unix_ms: u64) -> bool {
        let told = self.told.entry(host_id.to_string()).or_insert(false);
        if !*told && now_unix_ms.saturating_sub(since_unix_ms) >= self.debounce_ms {
            *told = true;
            return true;
        }
        false
    }

    /// The outage ended: how long it had lasted, or `None` when none was recorded.
    fn outage_ended(&mut self, host_id: &str, now_unix_ms: u64) -> Option<u64> {
        let since = self.since.remove(host_id)?;
        self.told.remove(host_id);
        Some(now_unix_ms.saturating_sub(since))
    }

    /// Forget every host not in `present` — an entry that left the roster holds no outage any more.
    fn retain_hosts(&mut self, present: &HashSet<&str>) {
        self.since
            .retain(|host_id, _| present.contains(host_id.as_str()));
        self.told
            .retain(|host_id, _| present.contains(host_id.as_str()));
    }
}

/// The events between two views of one roster (lifecycle-task endings are not in views).
///
/// Only hosts present in both views are compared: an entry that left the roster announces
/// nothing, and an automatic entry that appears announces nothing — a manual add is the
/// publisher's `AddedManually`, from `RosterUpdate::manual_add`. Hosts are visited in the
/// current view's order. `Reachability::Unknown` is neither evidence of an outage nor of a
/// recovery, so it leaves a recorded outage running.
pub fn diff_roster_views(
    previous: &[RosterHostView],
    current: &[RosterHostView],
    now_unix_ms: u64,
    debounce: &mut UnreachableDebounce,
) -> Vec<HostEvent> {
    let mut events = Vec::new();
    for view in current {
        let Some(was) = previous
            .iter()
            .find(|was| was.entry.host_id == view.entry.host_id)
        else {
            continue;
        };
        let host = host_ref(view);
        deadline_events(was, view, &host, &mut events);
        power_events(was, view, &host, &mut events);
        reachability_events(was, view, now_unix_ms, debounce, &host, &mut events);
    }
    let present: HashSet<&str> = current
        .iter()
        .map(|view| view.entry.host_id.as_str())
        .collect();
    debounce.retain_hosts(&present);
    events
}

/// The host a view's entry names.
pub(super) fn host_ref(view: &RosterHostView) -> HostRef {
    HostRef {
        host_id: view.entry.host_id.clone(),
        label: view.entry.label.clone(),
        kind: kind_str(view.entry.kind).to_string(),
    }
}

fn kind_str(kind: RosterHostKind) -> &'static str {
    match kind {
        RosterHostKind::Daemon => "daemon",
        RosterHostKind::Ssh => "ssh",
        RosterHostKind::Coder => "coder",
        RosterHostKind::Vm => "vm",
    }
}

/// What the scheduled shutdown did between the two views. A deadline that moved earlier is told
/// as scheduled again — the watcher's picture must move to the new, earlier time.
fn deadline_events(
    was: &RosterHostView,
    is: &RosterHostView,
    host: &HostRef,
    events: &mut Vec<HostEvent>,
) {
    let previous = was
        .lifecycle
        .as_ref()
        .and_then(|lifecycle| lifecycle.shutdown_at_unix_ms);
    let current = is
        .lifecycle
        .as_ref()
        .and_then(|lifecycle| lifecycle.shutdown_at_unix_ms);
    match (previous, current) {
        (None, None) => {}
        (None, Some(at_unix_ms)) => events.push(HostEvent::ShutdownScheduled {
            host: host.clone(),
            at_unix_ms,
            previous_unix_ms: None,
        }),
        (Some(previous_unix_ms), Some(at_unix_ms)) if at_unix_ms > previous_unix_ms => {
            events.push(HostEvent::ShutdownExtended {
                host: host.clone(),
                at_unix_ms,
                previous_unix_ms,
            });
        }
        (Some(previous_unix_ms), Some(at_unix_ms)) if at_unix_ms == previous_unix_ms => {}
        (Some(previous_unix_ms), Some(at_unix_ms)) => events.push(HostEvent::ShutdownScheduled {
            host: host.clone(),
            at_unix_ms,
            previous_unix_ms: Some(previous_unix_ms),
        }),
        (Some(previous_unix_ms), None) => events.push(HostEvent::ShutdownCancelled {
            host: host.clone(),
            previous_unix_ms,
        }),
    }
}

/// How the power changed between the two views: `started` / `stopped` on *reaching* `Running` /
/// `Stopped` — once per transition, nothing for the states in between (`Starting`, `Stopping`,
/// `Failed`, `Unknown`) and nothing for a lifecycle that disappeared.
fn power_events(
    was: &RosterHostView,
    is: &RosterHostView,
    host: &HostRef,
    events: &mut Vec<HostEvent>,
) {
    let (Some(was_lifecycle), Some(is_lifecycle)) = (&was.lifecycle, &is.lifecycle) else {
        return;
    };
    match (&was_lifecycle.power, &is_lifecycle.power) {
        (was_power, is_power) if was_power == is_power => {}
        (_, HostPower::Running) => events.push(HostEvent::Started { host: host.clone() }),
        (_, HostPower::Stopped) => events.push(HostEvent::Stopped { host: host.clone() }),
        _ => {}
    }
}

/// How the reachability changed between the two views: an outage starts silently, is told once
/// once the debounce has passed, and is closed by a `reachable again` naming how long it lasted.
fn reachability_events(
    was: &RosterHostView,
    is: &RosterHostView,
    now_unix_ms: u64,
    debounce: &mut UnreachableDebounce,
    host: &HostRef,
    events: &mut Vec<HostEvent>,
) {
    match (&was.reachability, &is.reachability) {
        (Reachability::Unreachable(_), Reachability::Reachable) => {
            if let Some(away_ms) = debounce.outage_ended(&host.host_id, now_unix_ms) {
                events.push(HostEvent::Reachable {
                    host: host.clone(),
                    away_ms,
                });
            }
        }
        (_, Reachability::Unreachable(reason)) => {
            let since_unix_ms = debounce.outage_since(&host.host_id, now_unix_ms);
            if debounce.outage_due(&host.host_id, since_unix_ms, now_unix_ms) {
                events.push(HostEvent::Unreachable {
                    host: host.clone(),
                    reason: reason.clone(),
                });
            }
        }
        // Reachable → Reachable, and `Unknown` on either side: no fresh evidence of an outage
        // or of a recovery.
        _ => {}
    }
}

/// How a lifecycle task ended, as the `HostEvent` to build from it.
pub(super) enum TaskEnding {
    Finished(i32),
    Failed(String),
}
