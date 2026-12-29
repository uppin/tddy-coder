//! What one commit changed, in the counts a tool summary carries.

use serde::{Deserialize, Serialize};

/// Files a change created, updated and removed. A rename is one removed and one created.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct FileCounts {
    pub created: u32,
    pub updated: u32,
    pub removed: u32,
}

/// Lines a change added and removed. A binary file contributes none.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct LineCounts {
    pub added: u64,
    pub removed: u64,
}

/// What one mutating tool call did to its conversation's worktree — the `worktreeChange` object on
/// that call's result and summary.
///
/// `commit` is the short hash of the commit that recorded the change, and is absent when the call
/// changed nothing (no commit is made then). Bounded by construction: no paths, so a turn of fifty
/// calls adds fifty small objects to its outcome, not fifty file lists.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeChange {
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub commit: Option<String>,
    pub files: FileCounts,
    pub lines: LineCounts,
}

/// The key a call's result carries its [`WorktreeChange`] under — or, when the call ran but its
/// commit failed, `{"error": …}`.
pub const WORKTREE_CHANGE_KEY: &str = "worktreeChange";
