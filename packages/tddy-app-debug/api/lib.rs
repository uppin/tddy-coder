//! The interface of `tddy-app-debug`: the port the exec-tool handler is given the app debug tools
//! through, and the values that cross it.
//!
//! What runs stays out: the gate, the pump, the stores, the sources, the audit log, the service and
//! `AppDebug` itself are the implementation's.
//!
//! This file is the crate root of the `tddy_app_debug_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
