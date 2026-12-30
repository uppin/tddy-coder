//! The interface of `tddy-subagent-worktree`: the values a conversation's worktree reports, and
//! the ports a caller holds it through.
//!
//! The [`crate::api`] module holds what a caller of a conversation worktree reads: the id it names
//! a conversation by (`ConversationId`) and which tools change a worktree (`ToolEffect`), what one
//! mutating tool call changed (`WorktreeChange`), what a pull, a diff, a reset and a sync
//! report, and why one failed (`WorktreeError`). `conversation_worktrees` and `conversation_call`
//! are the ports the implementation is installed behind. The git work itself — creating,
//! committing, pulling, resetting, syncing — stays in the implementation.
//!
//! This file is the crate root of the `tddy_subagent_worktree_api` crate: `mod.rs` beside it
//! holds the interface.

#[path = "mod.rs"]
pub mod api;
