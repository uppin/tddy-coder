//! Session storage on disk: session directories, the workflow error type and
//! declarative session actions.
//!
//! Extracted from `tddy-core`, which re-exports every module at its old path.
//!
// The interface: the `tddy_session_store_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it.
pub use tddy_session_store_api::api;

pub mod error;
pub mod output;
pub mod session_actions;
