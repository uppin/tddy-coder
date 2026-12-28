//! The plugin wiring point lives in the build's interface,
//! [`tddy_build_api::api::plugin`]. Re-exported at the old path for the engine and
//! the crates that stay; new code should name the interface.

pub use tddy_build_api::api::plugin::*;
