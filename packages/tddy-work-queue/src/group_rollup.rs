//! A group's rolled-up status (`#pr-groups` 1/5): derived from its members' own statuses on every
//! read, never stored, so it cannot go stale.
//!
//! The phase: `merged` only when every member is merged; `open` while any member is open; `planned`
//! when none is open and some are planned; `closed` for the rest; `empty` for a group with no
//! members. Checks are summed over the members' heads. A member needs **attention** when its derived
//! status is `has-conflicts`, `needs-repoint` or `blocked`, or when any of its checks failed — one
//! entry per member and reason.

use tddy_core::changeset::WorkItem;
use tddy_service::proto::work_queue::{GroupRollupView, WorkItemStatus};

/// Where one member's PR stands.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MemberPhase {
    Planned,
    Open,
    Merged,
    Closed,
}

/// Why a member needs action.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AttentionReason {
    Conflicts,
    NeedsRepoint,
    Blocked,
    ChecksFailed,
}

impl AttentionReason {
    /// The wire word: `conflicts`, `needs-repoint`, `blocked`, `checks-failed`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Conflicts => "conflicts",
            Self::NeedsRepoint => "needs-repoint",
            Self::Blocked => "blocked",
            Self::ChecksFailed => "checks-failed",
        }
    }
}

/// Check runs, counted.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default)]
pub struct CheckCounts {
    pub running: u32,
    pub failed: u32,
    pub succeeded: u32,
}

/// What the roll-up reads of one member.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberFacts {
    pub item_id: String,
    pub phase: MemberPhase,
    /// The member's derived (or overridden) internal status kind, e.g. `has-conflicts`.
    pub internal_status: Option<String>,
    pub checks: CheckCounts,
}

/// The group's phase.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum RollupPhase {
    Empty,
    Planned,
    Open,
    Merged,
    Closed,
}

impl RollupPhase {
    /// The wire word: `empty`, `planned`, `open`, `merged`, `closed`.
    pub fn as_str(self) -> &'static str {
        match self {
            Self::Empty => "empty",
            Self::Planned => "planned",
            Self::Open => "open",
            Self::Merged => "merged",
            Self::Closed => "closed",
        }
    }
}

/// One member that needs action, and why.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct MemberAttention {
    pub item_id: String,
    pub reason: AttentionReason,
}

/// A group's status, rolled up from its members.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GroupRollup {
    pub phase: RollupPhase,
    pub member_count: u32,
    pub merged: u32,
    pub open: u32,
    pub planned: u32,
    pub closed: u32,
    pub checks: CheckCounts,
    /// In member order, then reason order (`Conflicts`, `NeedsRepoint`, `Blocked`, `ChecksFailed`).
    pub attention: Vec<MemberAttention>,
}

/// Roll `members` (in group order) up into the group's status.
pub fn rollup(members: &[MemberFacts]) -> GroupRollup {
    let _ = members;
    // TODO(group-model): implement
    unimplemented!("rollup")
}

/// What the roll-up reads of `member`, given the status the queue's status view built for it: the
/// phase from its live PR state (else its recorded `pr_status`, else planned), its internal status
/// and its check counts.
pub fn member_facts(member: &WorkItem, status: &WorkItemStatus) -> MemberFacts {
    let _ = (member, status);
    // TODO(group-model): implement
    unimplemented!("member_facts")
}

/// The roll-up as the wire's `GroupRollupView`.
pub fn rollup_view(rollup: &GroupRollup) -> GroupRollupView {
    let _ = rollup;
    // TODO(group-model): implement
    unimplemented!("rollup_view")
}
