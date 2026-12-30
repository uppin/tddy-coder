//! The interface of `tddy-host-service`: the daemons a request may be routed to and how it is,
//! the hosts a daemon remembers and derives, a host's lifecycle and the hosts roster.
//!
//! What probes, persists and serves stays in `tddy-host-service`, which re-exports this interface
//! at every old path.
//!
//! This file is the crate root of the `tddy_host_service_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
