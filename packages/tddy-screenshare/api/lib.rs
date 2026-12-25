//! The interface of `tddy-screenshare`: the client port, target/credential types, keysym helper,
//! and readiness/inspect vocabulary.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_screenshare_api` crate, and
//! the implementation re-exports it; under Cargo this file is never compiled (the parent's
//! `src/lib.rs` includes `mod.rs` directly).

#[path = "mod.rs"]
pub mod api;
