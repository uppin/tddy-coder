//! The interface of `tddy-telegram`: the sender and bot-identity ports, keyboard rows,
//! recorded HTML message value, and integration status id.
//!
//! The Bazel crate root only: under Bazel this target is the `tddy_telegram_api` crate, and
//! the implementation re-exports it; under Cargo this file is never compiled (the parent's
//! `src/lib.rs` includes `mod.rs` directly).

#[path = "mod.rs"]
pub mod api;
