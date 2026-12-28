//! The error types live in the store's interface, [`tddy_session_store_api::api::error`].
//! Re-exported at the old path for existing callers (`tddy-session-actions` runs the actions
//! engine on them); new code should name the interface.

pub use tddy_session_store_api::api::error::*;
