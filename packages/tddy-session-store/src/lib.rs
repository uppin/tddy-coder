//! Session storage on disk: session directories and the workflow error type. The values and ports
//! of declarative session actions are in its interface; the engine over them is
//! `tddy-session-actions`.
//!
//! Extracted from `tddy-core`, which re-exports every module at its old path.
//!
// The interface: the `tddy_session_store_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it.
pub use tddy_session_store_api::api;

pub mod error;
pub mod output;
