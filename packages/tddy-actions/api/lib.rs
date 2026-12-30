//! The interface of `tddy-actions`: its action vocabulary and the runtime port.
//!
//! The [`crate::api`] module holds what a caller of an action needs to name: the `spec` types
//! (with `ActionSpec::validate`), `ActionError`, `ActionCatalog`, the session-manifest and
//! build-action fields and their `into_spec` conversions, `apply_result_kind` and the
//! `ActionRuntime` port. What runs stays out: the runtimes are the implementation's.
//!
//! This file is the crate root of the `tddy_actions_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
