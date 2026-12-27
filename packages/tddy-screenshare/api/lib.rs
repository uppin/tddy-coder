//! The interface of `tddy-screenshare`: the client port, target/credential types, keysym helper,
//! and readiness/inspect vocabulary.
//!
//! This file is the crate root of the `tddy_screenshare_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
