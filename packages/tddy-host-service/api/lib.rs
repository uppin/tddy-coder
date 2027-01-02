//! The interface of `tddy-host-service`: the daemons a request may be routed to and how it is,
//! the hosts a daemon remembers and derives, a host's lifecycle and the hosts roster; the prompts
//! a host raises, the keypair their answers are encrypted to, the desktops attached to a host and
//! the lookup of a user's ssh-agent.
//!
//! What probes, persists, holds state and serves stays in `tddy-host-service`, whose public surface
//! includes this interface.
//!
//! This file is the crate root of the `tddy_host_service_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
