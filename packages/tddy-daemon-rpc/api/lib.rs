//! The interface of `tddy-daemon-rpc`: the pure port traits, value types, and protocol constants
//! that callers and composition roots wire into the daemon's RPC-family handlers.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_daemon_rpc_api` crate, and the
//! implementation re-exports it; under Cargo this file is never compiled (the parent's `src/lib.rs`
//! includes `mod.rs` directly).

#[path = "mod.rs"]
pub mod api;
