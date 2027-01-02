//! A merge held on the trunk's health (`#queue-truth` 12/12): [`evaluate_with_trunk`] is
//! [`evaluate`](crate::schedule::evaluate) with one more condition, read from what the queue keeps
//! of its trunk.

use tddy_changeset_format::changeset::{Schedule, ScheduleKind};

use crate::schedule::{
    condition, evaluate, merge_conditions, view_of, Condition, ConditionState, ScheduleSnapshot,
    ScheduleView,
};

/// The trunk a merge lands on, as the queue keeps it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TrunkVerdict {
    Green,
    Running,
    Red {
        since_unix_ms: u64,
        failing: Vec<String>,
    },
    /// The queue has not read its trunk yet.
    Unknown,
}

/// The name of the merge condition on the trunk's health.
pub const TRUNK_CONDITION: &str = "trunk";

fn trunk_condition(trunk: &TrunkVerdict) -> Condition {
    let (state, detail) = match trunk {
        TrunkVerdict::Green => (
            ConditionState::Met,
            "the trunk's checks are green".to_string(),
        ),
        TrunkVerdict::Unknown => (ConditionState::Waiting, "trunk not read yet".to_string()),
        TrunkVerdict::Running => (
            ConditionState::Waiting,
            "the trunk's checks are running".to_string(),
        ),
        TrunkVerdict::Red { failing, .. } if failing.is_empty() => {
            (ConditionState::Blocked, "the trunk is red".to_string())
        }
        TrunkVerdict::Red { failing, .. } => (
            ConditionState::Blocked,
            format!("the trunk is red: {}", failing.join(", ")),
        ),
    };
    condition(TRUNK_CONDITION, state, detail)
}

/// [`evaluate`], with a merge also held on `trunk`: blocked while it is red, naming its failing
/// checks; waiting while they run, and while the trunk has not been read yet (a merge never goes
/// through on a trunk nobody looked at); met when green. Propagates are not held on it.
pub fn evaluate_with_trunk(
    schedule: &Schedule,
    snapshot: &ScheduleSnapshot,
    trunk: &TrunkVerdict,
) -> ScheduleView {
    let mut conditions = match &schedule.kind {
        ScheduleKind::Merge { skip_review } => merge_conditions(*skip_review, snapshot),
        ScheduleKind::Propagate => return evaluate(schedule, snapshot),
    };
    conditions.push(trunk_condition(trunk));
    view_of(schedule, conditions)
}
