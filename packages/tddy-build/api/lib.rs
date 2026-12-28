//! The interface of `tddy-build`: the plugin vocabulary every build plugin knows
//! without the engine.
//!
//! This file is the crate root of the `tddy_build_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate at `tddy_build::api`.

#[path = "mod.rs"]
pub mod api;
