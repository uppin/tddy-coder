//! The interface of `tddy-daemon-rpc`: the pure port traits, value types, and protocol constants
//! that callers and composition roots wire into the daemon's RPC-family handlers.
//!
//! This file is the crate root of the `tddy_daemon_rpc_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
