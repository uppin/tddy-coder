//! The interface of `tddy-session-activity`: the hook request / decision codecs, the host's
//! process-table probes, and the ports a leaf crate needs to publish a session's notifications
//! and name its sessions.
//!
//! This file is the crate root of the `tddy_session_activity_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate (`pub use tddy_session_activity_api::api;`),
//! so every old path keeps resolving.

#[path = "mod.rs"]
pub mod api;
