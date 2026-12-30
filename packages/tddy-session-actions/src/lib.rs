//! Session actions run against one session: listing and invoking them from a session directory,
//! the background jobs that run them, and the pipeline that validates and chains their results.
//!
//! They read the session's `changeset.yaml` through the changeset store's `:api`. The engine of
//! the declarative action store is here too; its values and ports are the session store's `:api`.
//!
//! Extracted from `tddy-core`, which re-exports every module at its old path.

pub mod session_action_jobs;
pub mod session_action_pipeline;
pub mod session_actions;

// The changeset reader, named at the `crate::` path these modules used inside `tddy-core`.
use tddy_changeset_api::api::store::read_changeset_on;
