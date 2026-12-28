//! The interface of `tddy-projects`: project rows, the registry port and the RPC handler port.
//!
//! What reads and writes the registry stays in `tddy-projects`, which re-exports this interface at
//! every old path.
//!
//! This file is the crate root of the `tddy_projects_api` crate: `mod.rs` beside it holds the
//! interface, and the implementation re-exports the crate.

#[path = "mod.rs"]
pub mod api;
