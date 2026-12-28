//! The interface of `tddy-sandbox`: the plan and spec values, the egress policy, the error and the
//! log-name constants that callers and composition roots wire the platform backends with.
//!
//! This file is the crate root of the `tddy_sandbox_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
