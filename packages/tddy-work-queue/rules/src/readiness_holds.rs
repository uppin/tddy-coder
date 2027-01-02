//! What holds a ready item back (`#queue-truth` 6/12): the queue's limits — CI slots, the lane cap, a
//! host's disk floor — and a host's scheduled shutdown. An item is held only when its needs are met;
//! an unmet need is reported as the need, never as a hold.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tddy_changeset_format::changeset::{BadgeTone, QueueLimits, WorkItem, WorkQueue};

use crate::item_signals::{
    lifecycle_signal, SessionLifecycle, SignalValue, SignalWrite, SESSION_LIFECYCLE_KEY,
};
use crate::trunk_state::{has_open_pr, is_red};
use crate::waves::{merged_items, wave_items};

/// How close a host's scheduled shutdown must be to hold new starts on it.
pub const SHUTDOWN_WINDOW: Duration = Duration::from_secs(30 * 60);

/// The signal keys holds are shown under, one per kind.
pub const CI_SLOTS_KEY: &str = "limits.ci_slots";
pub const LANE_CAP_KEY: &str = "limits.lane_cap";
pub const DISK_FLOOR_KEY: &str = "limits.disk_floor";
pub const HOST_SHUTDOWN_KEY: &str = "limits.host_shutdown";
pub const TRUNK_RED_KEY: &str = "trunk.red";

/// What the daemon knows outside the queue when holds are evaluated.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HoldFacts {
    /// Items whose PR head has checks queued or running (from the GitHub inbox).
    pub items_with_running_checks: BTreeSet<String>,
    /// The host each item's session would start on (its target, else the queue's host).
    pub host_of_item: BTreeMap<String, String>,
    /// What the host roster knows of each host.
    pub hosts: BTreeMap<String, HostFacts>,
}

/// One host, as the roster reports it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct HostFacts {
    pub free_disk_bytes: Option<u64>,
    pub shutdown_at_unix_ms: Option<u64>,
}

/// Why an item is held.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Hold {
    CiSlots {
        used: u32,
        cap: u32,
    },
    LaneCap {
        used: u32,
        cap: u32,
    },
    DiskFloor {
        host: String,
        free_bytes: u64,
        floor_bytes: u64,
    },
    HostShuttingDown {
        host: String,
        at_unix_ms: u64,
    },
    /// `#queue-truth` 12/12: the trunk is red — holds every item with an open PR.
    TrunkRed {
        since_unix_ms: u64,
    },
}

/// An item's readiness: its unmet needs come first, then its holds.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ItemReadiness {
    NeedsUnmet(Vec<String>),
    Held(Vec<Hold>),
    Ready,
}

/// Every item's readiness in `queue` under its limits and `facts`, at `now_unix_ms`. Only an item in
/// no flight is held: one whose session runs (its `session.lifecycle` signal reads running) or whose
/// checks run counts against the limits and reads [`ItemReadiness::Ready`] itself. A landed item is
/// ready too, and an item with an unmet need reports the need, never a hold. Groups own no session
/// and are left out.
pub fn evaluate_readiness(
    queue: &WorkQueue,
    facts: &HoldFacts,
    now_unix_ms: u64,
) -> BTreeMap<String, ItemReadiness> {
    let units = wave_items(queue);
    let done: BTreeSet<String> = merged_items(queue).into_iter().collect();
    let checking: BTreeSet<&str> = units
        .iter()
        .map(String::as_str)
        .filter(|id| facts.items_with_running_checks.contains(*id))
        .collect();
    let running: BTreeSet<&str> = queue
        .nodes
        .iter()
        .filter(|item| session_is_running(item))
        .map(|item| item.node_id.as_str())
        .collect();
    let limits = queue.limits.clone().unwrap_or_default();
    let usage = Usage {
        limits: &limits,
        ci_used: checking.len() as u32,
        lane_used: running.len() as u32,
    };
    queue
        .nodes
        .iter()
        .filter(|item| !item.is_group())
        .map(|item| {
            let id = item.node_id.as_str();
            let unmet: Vec<String> = item
                .needs
                .iter()
                .filter(|need| units.contains(need) && !done.contains(*need))
                .cloned()
                .collect();
            let readiness = if !unmet.is_empty() {
                ItemReadiness::NeedsUnmet(unmet)
            } else if done.contains(id) || checking.contains(id) || running.contains(id) {
                ItemReadiness::Ready
            } else {
                let mut holds = usage.holds(id, facts, now_unix_ms);
                holds.extend(trunk_hold(queue, item));
                held_or_ready(holds)
            };
            (item.node_id.clone(), readiness)
        })
        .collect()
}

/// The hold a red trunk puts on `item`: every item with an open PR is held, an item without one is
/// not (`#queue-truth` 12/12).
fn trunk_hold(queue: &WorkQueue, item: &WorkItem) -> Option<Hold> {
    let trunk = queue.trunk.as_ref().filter(|trunk| is_red(trunk))?;
    has_open_pr(item).then(|| Hold::TrunkRed {
        since_unix_ms: trunk.red_since_unix_ms.unwrap_or(trunk.observed_at_unix_ms),
    })
}

fn held_or_ready(holds: Vec<Hold>) -> ItemReadiness {
    if holds.is_empty() {
        ItemReadiness::Ready
    } else {
        ItemReadiness::Held(holds)
    }
}

/// Whether `item`'s session reads running on its `session.lifecycle` signal.
fn session_is_running(item: &WorkItem) -> bool {
    let running = lifecycle_signal(&SessionLifecycle::Running)
        .value
        .map(|value| value.text);
    item.signals
        .iter()
        .any(|signal| signal.key == SESSION_LIFECYCLE_KEY && Some(&signal.text) == running.as_ref())
}

/// The queue's limits against what is in flight now.
struct Usage<'a> {
    limits: &'a QueueLimits,
    ci_used: u32,
    lane_used: u32,
}

impl Usage<'_> {
    /// The limit holds on an item not yet in flight, in the order CI slots, lane cap, disk floor,
    /// shutdown.
    fn holds(&self, item: &str, facts: &HoldFacts, now_unix_ms: u64) -> Vec<Hold> {
        let mut holds = Vec::new();
        if let Some(cap) = self.limits.ci_slots.filter(|cap| self.ci_used >= *cap) {
            holds.push(Hold::CiSlots {
                used: self.ci_used,
                cap,
            });
        }
        if let Some(cap) = self.limits.lane_cap.filter(|cap| self.lane_used >= *cap) {
            holds.push(Hold::LaneCap {
                used: self.lane_used,
                cap,
            });
        }
        let host = facts.host_of_item.get(item);
        let host_facts = host.and_then(|host| facts.hosts.get(host).map(|known| (host, known)));
        if let Some((host, known)) = host_facts {
            let below_floor = self
                .limits
                .disk_floor_bytes
                .zip(known.free_disk_bytes)
                .filter(|(floor, free)| free < floor);
            if let Some((floor_bytes, free_bytes)) = below_floor {
                holds.push(Hold::DiskFloor {
                    host: host.clone(),
                    free_bytes,
                    floor_bytes,
                });
            }
            let window_ms = SHUTDOWN_WINDOW.as_millis() as u64;
            if let Some(at_unix_ms) = known
                .shutdown_at_unix_ms
                .filter(|at| *at <= now_unix_ms.saturating_add(window_ms))
            {
                holds.push(Hold::HostShuttingDown {
                    host: host.clone(),
                    at_unix_ms,
                });
            }
        }
        holds
    }
}

/// The signal writes that make an item show `holds` — setting each kind it has and clearing each it
/// has not, so a released hold disappears. The trunk's hold is not among them: `trunk.red` is
/// written by the trunk source (`#queue-truth` 12/12), the one writer of the trunk's signals, and
/// this sync never clears it.
pub fn hold_signals(holds: &[Hold]) -> Vec<SignalWrite> {
    [
        CI_SLOTS_KEY,
        LANE_CAP_KEY,
        DISK_FLOOR_KEY,
        HOST_SHUTDOWN_KEY,
    ]
    .into_iter()
    .map(|key| SignalWrite {
        key: key.to_string(),
        value: holds
            .iter()
            .find(|hold| hold.key() == key)
            .map(|hold| SignalValue {
                text: hold.to_string(),
                tone: BadgeTone::Info,
            }),
    })
    .collect()
}

impl Hold {
    /// The signal key this kind of hold is shown under.
    pub fn key(&self) -> &'static str {
        match self {
            Self::CiSlots { .. } => CI_SLOTS_KEY,
            Self::LaneCap { .. } => LANE_CAP_KEY,
            Self::DiskFloor { .. } => DISK_FLOOR_KEY,
            Self::HostShuttingDown { .. } => HOST_SHUTDOWN_KEY,
            Self::TrunkRed { .. } => TRUNK_RED_KEY,
        }
    }
}

/// The reason an item is held, as the readiness text and the Start warning show it.
impl std::fmt::Display for Hold {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::CiSlots { used, cap } => write!(f, "held: CI slots {used}/{cap}"),
            Self::LaneCap { used, cap } => write!(f, "held: lane cap {used}/{cap}"),
            Self::DiskFloor {
                host,
                free_bytes,
                floor_bytes,
            } => write!(
                f,
                "held: {host} has {} free, floor {}",
                gib(*free_bytes),
                gib(*floor_bytes)
            ),
            Self::HostShuttingDown { host, at_unix_ms } => {
                write!(
                    f,
                    "held: {host} shutting down at {}",
                    clock_time(*at_unix_ms)
                )
            }
            Self::TrunkRed { since_unix_ms } => {
                write!(
                    f,
                    "held: the trunk is red since {}",
                    clock_time(*since_unix_ms)
                )
            }
        }
    }
}

const GIB: u64 = 1 << 30;

/// `bytes` in GiB, whole when they are, else to one decimal.
fn gib(bytes: u64) -> String {
    if bytes / GIB * GIB == bytes {
        format!("{} GiB", bytes / GIB)
    } else {
        format!("{:.1} GiB", bytes as f64 / GIB as f64)
    }
}

/// The UTC time of day of a unix-ms instant, `HH:MM UTC`.
fn clock_time(unix_ms: u64) -> String {
    let minutes = unix_ms / 60_000 % (24 * 60);
    format!("{:02}:{:02} UTC", minutes / 60, minutes % 60)
}

/// The holds `item` shows, from the signals written onto it: one text per kind, in the order CI
/// slots, lane cap, disk floor, shutdown, red trunk. Empty when nothing holds it.
pub fn hold_texts(item: &WorkItem) -> Vec<String> {
    [
        CI_SLOTS_KEY,
        LANE_CAP_KEY,
        DISK_FLOOR_KEY,
        HOST_SHUTDOWN_KEY,
        TRUNK_RED_KEY,
    ]
    .into_iter()
    .filter_map(|key| item.signals.iter().find(|signal| signal.key == key))
    .map(|signal| signal.text.clone())
    .collect()
}

/// Replace `queue`'s limits with `limits`; a set with no limit in it clears them.
pub fn set_limits(queue: &mut WorkQueue, limits: QueueLimits) {
    queue.limits = (limits != QueueLimits::default()).then_some(limits);
}
