//! The interface of `tddy-session-files`: the context-doc and attachment values, and the ports a
//! caller lists and materializes a session's files through.
//!
//! This file is the crate root of the `tddy_session_files_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate (`pub use
//! tddy_session_files_api::api;`), so every old path keeps resolving.

#[path = "mod.rs"]
pub mod api;
