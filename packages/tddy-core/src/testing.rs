//! Test builders, fakes and assertions for the types this crate re-exports, under one path.
//!
//! The builders live with the crates that own their types; callers import them here, as they import
//! those types through `tddy-core`.

pub use tddy_agent_backend::testing::*;
pub use tddy_changeset::testing::*;
