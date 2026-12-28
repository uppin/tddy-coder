//! The error type lives in the build's interface, [`tddy_build_api::api::error`].
//! Re-exported at the old path for the engine and the crates that stay; new code
//! should name the interface.

pub use tddy_build_api::api::error::*;
