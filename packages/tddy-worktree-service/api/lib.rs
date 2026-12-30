//! The interface of `tddy-worktree-service`: the values its callers share and the ports for the
//! operations that do I/O.
//!
//! What runs git, reads the disk or a target stays in `tddy-worktree-service`, which implements the
//! ports and re-exports this interface at every old path.
//!
//! This file is the crate root of the `tddy_worktree_service_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
