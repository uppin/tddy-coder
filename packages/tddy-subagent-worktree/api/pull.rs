//! What handing a conversation's commits to its caller takes and reports.

use serde::{Deserialize, Serialize};

use crate::api::change_facts::{FileCounts, LineCounts};

/// What a hand-over applied to the caller's worktree.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct PullOutcome {
    pub files: FileCounts,
    pub lines: LineCounts,
    /// Paths written with conflict markers because the caller changed the same lines.
    pub conflicts: Vec<String>,
}

/// Which commits a pull applies — both bounds **inclusive**, by short hash. `from` omitted: the
/// earliest commit not yet pulled; `to` omitted: the branch tip. The base is not a pullable commit.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct PullRange {
    pub from: Option<String>,
    pub to: Option<String>,
}

/// What a range pull applied to the caller's worktree.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RangePullOutcome {
    /// Short hashes applied, oldest first.
    pub commits: Vec<String>,
    /// Short hashes inside the range that were already pulled and so were not applied again.
    pub skipped: Vec<String>,
    pub files: FileCounts,
    pub lines: LineCounts,
    /// Paths written with conflict markers.
    pub conflicts: Vec<String>,
}
