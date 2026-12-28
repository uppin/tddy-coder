//! The errors of session action manifests and invocation helpers live in the store's interface,
//! [`tddy_session_store_api::api::session_actions`]. Re-exported at the old path.

pub use tddy_session_store_api::api::session_actions::{
    classify_session_actions_exit_code, SessionActionsError,
};
