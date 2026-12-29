//! The interface of `tddy-pty`: the spawn values, the PTY registry and the spawn port.
//!
//! This file is the crate root of the `tddy_pty_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
