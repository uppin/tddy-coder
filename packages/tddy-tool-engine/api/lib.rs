//! The interface of `tddy-tool-engine`: what a caller of the exec tools reads, and the port that runs
//! one.
//!
//! This file is the crate root of the `tddy_tool_engine_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
