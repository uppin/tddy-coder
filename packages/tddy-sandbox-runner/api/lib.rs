//! The interface of `tddy-sandbox-runner`: what a host names to drive a jail — the relay's traits
//! and values, the egress guard, and the [`api::HostRelay`] port. The runner, the relay itself and
//! the dialing stay in `tddy-sandbox-runner`, which re-exports this interface at every old path.
//!
//! This file is the crate root of the `tddy_sandbox_runner_api` crate.

#[path = "mod.rs"]
pub mod api;
