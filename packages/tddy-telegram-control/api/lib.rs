//! The interface of `tddy-telegram-control`: inbound command/callback/outcome value types,
//! shortcut callback prefixes, and notification timing/size constants.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_telegram_control_api`
//! crate, and the implementation re-exports it; under Cargo this file is never compiled (the
//! parent's `src/lib.rs` includes `mod.rs` directly).

#[path = "mod.rs"]
pub mod api;
