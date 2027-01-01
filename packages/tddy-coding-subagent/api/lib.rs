//! The interface of `tddy-coding-subagent`: the launcher port, the values of a launch, what a host
//! reads from a coding agent's spec, and the ports of an open conversation and its approvals.
//!
//! This file is the crate root of the `tddy_coding_subagent_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports it.

#[path = "mod.rs"]
pub mod api;
