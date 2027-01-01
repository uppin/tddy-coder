//! What holds a ready item back (`#queue-truth` 6/12): the queue's limits — CI slots, the lane cap, a
//! host's disk floor — and a host's scheduled shutdown. An item is held only when its needs are met;
//! an unmet need is reported as the need, never as a hold.

use std::collections::{BTreeMap, BTreeSet};
use std::time::Duration;

use tddy_changeset_format::changeset::WorkQueue;

use crate::item_signals::SignalWrite;

/// How close a host's scheduled shutdown must be to hold new starts on it.
pub const SHUTDOWN_WINDOW: Duration = Duration::from_secs(30 * 60);

/// The signal keys holds are shown under, one per kind.
pub const CI_SLOTS_KEY: &str = "limits.ci_slots";
pub const LANE_CAP_KEY: &str = "limits.lane_cap";
pub const DISK_FLOOR_KEY: &str = "limits.disk_floor";
pub const HOST_SHUTDOWN_KEY: &str = "limits.host_shutdown";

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
/// checks run counts against the limits and reads [`ItemReadiness::Ready`] itself.
pub fn evaluate_readiness(
    queue: &WorkQueue,
    facts: &HoldFacts,
    now_unix_ms: u64,
) -> BTreeMap<String, ItemReadiness> {
    // TODO(readiness-limits): implement
    let _ = (facts, now_unix_ms);
    queue
        .nodes
        .iter()
        .map(|item| (item.node_id.clone(), ItemReadiness::Ready))
        .collect()
}

/// The signal writes that make an item show `holds` — setting each kind it has and clearing each it
/// has not, so a released hold disappears.
pub fn hold_signals(holds: &[Hold]) -> Vec<SignalWrite> {
    // TODO(readiness-limits): implement
    let _ = holds;
    Vec::new()
}
