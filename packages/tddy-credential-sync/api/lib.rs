//! The interface of `tddy-credential-sync`: what crosses the wire and the standing of a record.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_credential_sync_api` crate,
//! and the implementation re-exports it; under Cargo this file is never compiled (the parent's
//! `src/lib.rs` includes `mod.rs` directly through its `_api_dispatch` module).

#[path = "mod.rs"]
pub mod api;
