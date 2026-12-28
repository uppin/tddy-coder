//! The session-directory layout lives in the session store's interface
//! ([`tddy_session_store_api::api::output`]); the creators of a session directory live in
//! `tddy-changeset` now. Both are re-exported here at the old path for existing callers; new code
//! should name them there.

pub use tddy_changeset::session_dir::{
    create_session_dir_in_on, create_session_dir_under_on, create_session_dir_with_id_on,
};
pub use tddy_session_store_api::api::output::*;
