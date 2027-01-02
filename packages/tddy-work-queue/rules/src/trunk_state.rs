//! The queue's trunk as readiness (`#queue-truth` 12/12): what the queue keeps of its trunk's tip and
//! checks, the verdict a merge condition reads from it, and the signals each item with an open PR
//! shows — held while the trunk is red (`trunk.red`), and how far its branch is behind the tip
//! (`trunk.behind`, information, never a hold, and no count).

use std::collections::BTreeSet;

use tddy_changeset_format::changeset::{BadgeTone, TrunkChecks, TrunkState, WorkItem};

use crate::item_signals::{SignalValue, SignalWrite, MAX_SIGNAL_TEXT_CHARS};
use crate::pr_changes::{listed_names, pr_has_ended};
use crate::readiness_holds::TRUNK_RED_KEY;
use crate::schedule::TrunkVerdict;
use crate::waves::is_merged;

/// The signal an item's distance from the trunk shows under.
pub const TRUNK_BEHIND_KEY: &str = "trunk.behind";

/// What one reading of the trunk is, for the queue that last kept `previous`. A reading that says
/// what `previous` already says is `previous` itself, stamps and all, so an unchanged trunk changes
/// nothing; a red trunk keeps the moment it turned red through new tips that stay red.
pub fn next_trunk(
    previous: Option<&TrunkState>,
    branch: &str,
    tip_sha: &str,
    checks: &TrunkChecks,
    now_unix_ms: u64,
) -> TrunkState {
    if let Some(same) = previous
        .filter(|kept| kept.branch == branch && kept.tip_sha == tip_sha && &kept.checks == checks)
    {
        return same.clone();
    }
    let red_since_unix_ms = match checks {
        TrunkChecks::Red { .. } => previous
            .filter(|kept| matches!(kept.checks, TrunkChecks::Red { .. }))
            .and_then(|kept| kept.red_since_unix_ms)
            .or(Some(now_unix_ms)),
        TrunkChecks::Green | TrunkChecks::Running => None,
    };
    TrunkState {
        branch: branch.to_string(),
        tip_sha: tip_sha.to_string(),
        checks: checks.clone(),
        red_since_unix_ms,
        observed_at_unix_ms: now_unix_ms,
    }
}

/// The verdict a merge reads from the queue's trunk; unknown while the queue has not read one.
pub fn trunk_verdict(trunk: Option<&TrunkState>) -> TrunkVerdict {
    match trunk {
        None => TrunkVerdict::Unknown,
        Some(state) => match &state.checks {
            TrunkChecks::Green => TrunkVerdict::Green,
            TrunkChecks::Running => TrunkVerdict::Running,
            TrunkChecks::Red { failing } => TrunkVerdict::Red {
                since_unix_ms: state.red_since_unix_ms.unwrap_or(state.observed_at_unix_ms),
                failing: failing.clone(),
            },
        },
    }
}

/// Whether `item` has a pull request still to merge: one that is assigned and neither merged nor
/// closed. The trunk holds these, and marks how far behind it they are.
pub fn has_open_pr(item: &WorkItem) -> bool {
    item.pr.is_some() && !is_merged(item) && !pr_has_ended(item)
}

/// Whether `trunk` is red.
pub fn is_red(trunk: &TrunkState) -> bool {
    matches!(trunk.checks, TrunkChecks::Red { .. })
}

/// The writes that make `item` show `trunk`: `trunk.red` while the trunk is red and the item has an
/// open PR, `trunk.behind` while `behind` names it, each cleared
/// otherwise.
pub fn trunk_signals(
    item: &WorkItem,
    trunk: &TrunkState,
    behind: &BTreeSet<String>,
) -> Vec<SignalWrite> {
    let open = has_open_pr(item);
    let red = match &trunk.checks {
        TrunkChecks::Red { failing } if open => Some(SignalValue {
            text: listed_names("trunk red", "checks", failing),
            tone: BadgeTone::Danger,
        }),
        _ => None,
    };
    let behind = (open && behind.contains(&item.node_id)).then(|| SignalValue {
        text: behind_text(&trunk.branch),
        tone: BadgeTone::Info,
    });
    vec![
        SignalWrite {
            key: TRUNK_RED_KEY.to_string(),
            value: red,
        },
        SignalWrite {
            key: TRUNK_BEHIND_KEY.to_string(),
            value: behind,
        },
    ]
}

/// `behind master`; a branch name too long for a signal is left out.
fn behind_text(branch: &str) -> String {
    let text = format!("behind {branch}");
    if text.chars().count() <= MAX_SIGNAL_TEXT_CHARS {
        text
    } else {
        "behind the trunk".to_string()
    }
}
