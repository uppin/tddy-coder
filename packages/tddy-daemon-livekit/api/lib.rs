//! The interface of `tddy-daemon-livekit`: the ports and values the rest of the daemon names.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_daemon_livekit_api` crate, and
//! the implementation re-exports it; under Cargo this file is never compiled (the parent's
//! `src/lib.rs` includes `mod.rs` directly).

#[path = "mod.rs"]
pub mod api;
