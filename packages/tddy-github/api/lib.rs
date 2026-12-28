//! The interface of `tddy-github`: the pull-request, stack and trunk-feed values, traits and pure
//! parsers, the OAuth provider and the device-login types, the login-admission seam, and the
//! GitHub REST constants.
//!
//! This file is the crate root of the `tddy_github_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate. Its errors are the workflow error types
//! of `tddy-session-store`'s interface; the session-token types live in the session-token library
//! beside it, which this interface depends on.

#[path = "mod.rs"]
pub mod api;
