//! The interface of `tddy-toolcall`: the relay's values and ports.
//!
//! The [`crate::api`] module holds what a caller names without running the relay: the submit
//! channels, the transition port and its process slot, the request and response values, and the
//! `ssh-key` values. The listener, the client, the other executors' slots and every dispatch
//! function stay in the implementation; `tddy-toolcall` re-exports this interface at its old paths.
//!
//! This file is the crate root of the `tddy_toolcall_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
