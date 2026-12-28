//! Claude Code's decision for a hook that waited for an orchestrator's answer, moved to the crate's
//! interface ([`tddy_session_activity_api::api::hook_decision`]). Re-exported here at the module's
//! old path, so every hook path keeps printing the same decision.

pub use tddy_session_activity_api::api::hook_decision::*;
