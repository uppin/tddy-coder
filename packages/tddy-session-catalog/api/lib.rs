//! The interface of `tddy-session-catalog`: the build-target discovery port, the catalog values,
//! and the port over the per-session catalog.
//!
//! This file is the crate root of the `tddy_session_catalog_api` crate: `mod.rs` beside it holds
//! the interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
