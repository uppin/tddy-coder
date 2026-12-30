//! What a conversation changed between two of its commits.

use serde::{Deserialize, Serialize};

use crate::api::change_facts::{FileCounts, LineCounts};

/// The changes a conversation made after `from`, up to and including `to` — git's `from..to`.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct ConversationDiff {
    /// Short hash of the exclusive lower bound.
    pub from: String,
    /// Short hash of the inclusive upper bound.
    pub to: String,
    pub files: FileCounts,
    pub lines: LineCounts,
    /// Unified diff text (a binary file shows as git's `Binary files … differ`).
    pub diff: String,
    pub truncated: bool,
    /// The range spans a sync — a merge of the caller's changes — so `diff` and the counts include
    /// what the caller changed, not only what the subagent did.
    #[serde(rename = "includesCallerChanges")]
    pub includes_caller_changes: bool,
}
