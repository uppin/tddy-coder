//! The `.session.yaml` record and its port I/O, at the module's old path.
//!
//! The record and its pure accessors live in the format library
//! (`tddy_changeset_format::session_metadata`); its reads and writes through the filesystem
//! port live in the store `:api` (`tddy_changeset_api::api::session_metadata`).

pub use tddy_changeset_api::api::session_metadata::{
    read_session_metadata_on, set_pending_elicitation_on, update_activity_status_on,
    write_initial_tool_session_metadata_on, write_session_metadata_on,
};

pub use tddy_changeset_format::session_metadata::{
    is_orchestrator_role, paired_agent, reads_host_paths, InitialToolSessionMetadataOpts,
    SessionMetadata, ORCHESTRATOR_ROLE, PROJECT_HOME_ROLE, SESSION_METADATA_FILENAME,
};

#[cfg(test)]
#[path = "session_metadata_tests.rs"]
mod tests;
