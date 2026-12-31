//! A group's rolled-up status (`#pr-groups` 1/5): derived from its members' own statuses on every
//! read, never stored, so it cannot go stale.
//!
//! The phase: `merged` only when every member is merged; `open` while any member is open; `planned`
//! when none is open and some are planned; `closed` for the rest; `empty` for a group with no
//! members. Checks are summed over the members' heads. A member needs **attention** when its derived
//! status is `has-conflicts`, `needs-repoint` or `blocked`, or when any of its checks failed — one
//! entry per member and reason.

use tddy_changeset_api::api::changeset::{WorkItem, WorkQueue};
use tddy_service_interface::proto::work_queue::{
    GroupAttentionView, GroupRollupView, WorkItemStatus,
};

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

/// Fold each group's roll-up (`#pr-groups` 1/5) into its status row — `rows` in queue order, one
/// per node, the way both status readers build them (through the inbox, or from the stored record
/// when the daemon has no GitHub inbox). A group's wave is the highest wave among its members.
///
/// A group whose record names a member the queue no longer holds (a hand-edited record) reads no
/// roll-up, the way a cycle in the edges reads wave 0 — a corrupt record never fails the whole
/// status.
pub fn attach_to_rows(
    queue: &WorkQueue,
    derived: Option<&tddy_work_queue_rules::waves::QueueWaves>,
    rows: &mut [WorkItemStatus],
) {
    for (index, item) in queue.nodes.iter().enumerate() {
        if !item.is_group() {
            continue;
        }
        let Ok(members) = tddy_work_queue_rules::groups::members_in_order(queue, &item.node_id)
        else {
            continue;
        };
        let facts: Vec<MemberFacts> = members
            .iter()
            .filter_map(|member| {
                let row = queue
                    .nodes
                    .iter()
                    .position(|node| node.node_id == *member)?;
                Some(member_facts(&queue.nodes[row], &rows[row]))
            })
            .collect();
        if let Some(wave) = derived.and_then(|derived| {
            tddy_work_queue_rules::waves::group_waves(queue, &derived.waves)
                .into_iter()
                .find(|(group_id, _)| group_id == &item.node_id)
                .map(|(_, wave)| wave)
        }) {
            rows[index].wave = wave;
        }
        rows[index].group = Some(rollup_view(&rollup(&facts)));
    }
}

/// Roll `members` (in group order) up into the group's status.
pub fn rollup(members: &[MemberFacts]) -> GroupRollup {
    let checks = members
        .iter()
        .fold(CheckCounts::default(), |summed, member| CheckCounts {
            running: summed.running + member.checks.running,
            failed: summed.failed + member.checks.failed,
            succeeded: summed.succeeded + member.checks.succeeded,
        });
    let attention = members
        .iter()
        .flat_map(|member| {
            let reasons = [
                (
                    AttentionReason::Conflicts,
                    member.internal_status.as_deref() == Some("has-conflicts"),
                ),
                (
                    AttentionReason::NeedsRepoint,
                    member.internal_status.as_deref() == Some("needs-repoint"),
                ),
                (
                    AttentionReason::Blocked,
                    member.internal_status.as_deref() == Some("blocked"),
                ),
                (AttentionReason::ChecksFailed, member.checks.failed > 0),
            ];
            reasons
                .into_iter()
                .filter(|(_, applies)| *applies)
                .map(move |(reason, _)| MemberAttention {
                    item_id: member.item_id.clone(),
                    reason,
                })
        })
        .collect();
    let phase = if members.is_empty() {
        RollupPhase::Empty
    } else if members
        .iter()
        .any(|member| member.phase == MemberPhase::Open)
    {
        RollupPhase::Open
    } else if members
        .iter()
        .any(|member| member.phase == MemberPhase::Planned)
    {
        RollupPhase::Planned
    } else if members
        .iter()
        .all(|member| member.phase == MemberPhase::Merged)
    {
        RollupPhase::Merged
    } else {
        RollupPhase::Closed
    };
    let count_of = |phase: MemberPhase| {
        u32::try_from(
            members
                .iter()
                .filter(|member| member.phase == phase)
                .count(),
        )
        .expect("a member count fits a u32")
    };
    GroupRollup {
        phase,
        member_count: u32::try_from(members.len()).expect("a member count fits a u32"),
        merged: count_of(MemberPhase::Merged),
        open: count_of(MemberPhase::Open),
        planned: count_of(MemberPhase::Planned),
        closed: count_of(MemberPhase::Closed),
        checks,
        attention,
    }
}

/// What the roll-up reads of `member`, given the status the queue's status view built for it: the
/// phase from its live PR state (else its recorded `pr_status`, else planned), its internal status
/// and its check counts.
pub fn member_facts(member: &WorkItem, status: &WorkItemStatus) -> MemberFacts {
    let live_phase = status
        .pr
        .as_ref()
        .filter(|pr| pr.exists && !pr.state.is_empty())
        .and_then(|pr| phase_of(&pr.state));
    let phase = live_phase.or_else(|| {
        member
            .pr_status
            .as_ref()
            .and_then(|recorded| phase_of(&recorded.phase))
    });
    MemberFacts {
        item_id: member.node_id.clone(),
        phase: phase.unwrap_or(MemberPhase::Planned),
        internal_status: member
            .internal_status
            .as_ref()
            .map(|status| status.kind.clone()),
        checks: CheckCounts {
            running: status.checks_running,
            failed: status.checks_failed,
            succeeded: status.checks_succeeded,
        },
    }
}

/// The `MemberPhase` a wire state names: `merged`, `open` (a draft is still in play), `closed`;
/// `None` for anything else (`planned`, `error`, an empty live state).
fn phase_of(state: &str) -> Option<MemberPhase> {
    match state {
        "merged" => Some(MemberPhase::Merged),
        "open" | "draft" => Some(MemberPhase::Open),
        "closed" => Some(MemberPhase::Closed),
        _ => None,
    }
}

/// The roll-up as the wire's `GroupRollupView`.
pub fn rollup_view(rollup: &GroupRollup) -> GroupRollupView {
    GroupRollupView {
        phase: rollup.phase.as_str().to_string(),
        member_count: rollup.member_count,
        merged: rollup.merged,
        open: rollup.open,
        planned: rollup.planned,
        closed: rollup.closed,
        checks_running: rollup.checks.running,
        checks_failed: rollup.checks.failed,
        checks_succeeded: rollup.checks.succeeded,
        attention: rollup
            .attention
            .iter()
            .map(|attention| GroupAttentionView {
                item_id: attention.item_id.clone(),
                reason: attention.reason.as_str().to_string(),
            })
            .collect(),
    }
}
