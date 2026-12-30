//! The interface of `tddy-github-inbox`: the inbox's value types and its reads port.
//!
//! The [`crate::api`] module holds what a reader of the daemon's GitHub inbox names without
//! running any of it: the cached-row values, the subscription and its events, the inbox error,
//! and the [`GithubInboxReads`](crate::api::GithubInboxReads) port a reader takes.
//!
//! What runs stays out: the conditional feed, the cached rows and their revalidation are the
//! implementation's; `tddy-github-inbox` implements the port with `GithubInbox` and re-exports
//! this interface.
//!
//! This file is the crate root of the `tddy_github_inbox_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
