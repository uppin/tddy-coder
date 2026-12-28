//! The payload-to-request mapping of an agent's lifecycle hook, moved to the crate's interface
//! ([`tddy_session_activity_api::api::hook_request`]). Re-exported here at the module's old path,
//! so every hook path keeps mapping a payload the same way.

pub use tddy_session_activity_api::api::hook_request::*;
