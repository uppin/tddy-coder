//! The interface of `tddy-host-roster`: a roster's entries and launch scripts as values, the port
//! a session's hosts roster is served through and the port a launch reads the cached scripts
//! through.
//!
//! What probes, persists and installs stays in `tddy-host-roster`.
//!
//! This file is the crate root of the `tddy_host_roster_api` crate: `mod.rs` beside it holds the
//! interface.

#[path = "mod.rs"]
pub mod api;
