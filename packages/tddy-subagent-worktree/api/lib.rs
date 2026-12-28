//! The interface of `tddy-subagent-worktree`: the values a conversation's worktree reports.
//!
//! The [`crate::api`] module holds what a caller of a conversation worktree reads: what one
//! mutating tool call changed (`WorktreeChange` with its file and line counts), where a reset
//! goes and what it did (`ResetTarget`, `WorktreeReset`), and what a sync merged
//! (`WorktreeSync`, `SyncOutcome` with its subjects and path bound). The git work itself —
//! creating, committing, pulling, resetting, syncing — stays in the implementation;
//! `tddy-subagent-worktree` re-exports this interface at its old paths.
//!
//! This file is the crate root of the `tddy_subagent_worktree_api` crate: `mod.rs` beside it
//! holds the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
