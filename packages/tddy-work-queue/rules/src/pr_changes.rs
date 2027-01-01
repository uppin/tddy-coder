//! A pull request's state as item signals (`#queue-truth` 7/12): what the queue writes on an item
//! when its assigned PR changes — state, checks, review, mergeability — so the orchestrator hears
//! one `work_queue` change instead of a separate `github_pr` record.

use crate::item_signals::SignalWrite;

pub const PR_STATE_KEY: &str = "pr.state";
pub const PR_CHECKS_KEY: &str = "pr.checks";
pub const PR_REVIEW_KEY: &str = "pr.review";
pub const PR_MERGEABLE_KEY: &str = "pr.mergeable";

/// Where a pull request is.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PrState {
    Draft,
    Open,
    Merged,
    Closed,
}

/// Its checks at the head.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PrChecks {
    None,
    Running,
    Failed { names: Vec<String> },
    Passed,
}

/// What the queue knows of an item's pull request at one read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PrSnapshot {
    pub number: u64,
    pub state: PrState,
    pub head_sha: String,
    pub checks: PrChecks,
    /// GitHub's review decision (`APPROVED`, `CHANGES_REQUESTED`, `REVIEW_REQUIRED`), if any.
    pub review: Option<String>,
    /// `None` while GitHub is still computing it.
    pub mergeable: Option<bool>,
}

/// The signal writes that make an item show `snapshot`: one per key, the unset ones cleared.
pub fn pr_signals(snapshot: &PrSnapshot) -> Vec<SignalWrite> {
    // TODO(pr-state): implement
    let _ = snapshot;
    Vec::new()
}

/// The writes that clear every `pr.*` signal — for a PR no longer assigned to the item.
pub fn cleared_pr_signals() -> Vec<SignalWrite> {
    // TODO(pr-state): implement
    Vec::new()
}
