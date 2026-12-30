//! The interface of `tddy-log`: the port that points the process's log output into a session
//! directory. The logger's state and its file writes stay in the implementation.
//!
//! This file is the crate root of the `tddy_log_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
