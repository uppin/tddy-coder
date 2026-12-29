//! The interface of `tddy-session-worktree`: the ports a caller reads a session's worktree through.
//!
//! The [`crate::api`] module holds what a caller names without reaching the filesystem or git.
//! The implementations stay in `tddy-session-worktree`, which re-exports this interface.
//!
//! This file is the crate root of the `tddy_session_worktree_api` crate: `mod.rs` beside it
//! holds the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
