//! The interface of `tddy-daemon-sandbox`: the values its callers share with it and the
//! [`api::SandboxBackend`] port a wiring crate installs the platform backends behind.
//!
//! This file is the crate root of the `tddy_daemon_sandbox_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
