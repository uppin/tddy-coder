//! Declarative **session actions**: YAML manifests under `<session>/actions`, validation, invocation contracts.
//!
//! See **[session-actions.md](../../../../docs/ft/coder/session-actions.md)**. CLI wiring — argument parsing, stdout and exit codes — lives in **tddy-tools** (`session_actions_cli`).
//!
//! The values a manifest, a discovery result and an invocation summary name are the session store's
//! interface ([`tddy_session_store_api::api::session_actions`]); the engine over them is here.

mod arch;
mod authoring;
mod engine;
mod invoke;
mod list;
mod manifest;
mod paths;
// Public only because `tddy_core::session_action_jobs::runner` — which reads the changeset —
// reaches it. Not API. Note that `block_on` panics when called from inside a current-thread
// runtime (it uses `block_in_place`).
#[doc(hidden)]
pub mod runtime;
mod session_dir;
mod summary;
mod tool_gate;
mod validate;

pub use arch::ensure_action_architecture;
pub use authoring::{
    author_prompt, extract_manifest_yaml, prevalidate_manifest_yaml, MAX_AUTHOR_ATTEMPTS,
    MAX_MANIFEST_BYTES,
};
pub use engine::FsSessionActionEngine;
pub use invoke::{finalize_invocation_record, invoke_action_core, run_manifest_command};
pub use list::{
    list_action_summaries_on, ActionListResult, ActionSummary, DiscoveryQuery,
    FsActionSummaryLister,
};
pub use manifest::{parse_action_manifest_file_on, parse_action_manifest_yaml, ActionManifest};
pub use paths::{
    derive_repo_key, repo_actions_root, resolve_action_manifest_path, resolve_allowlisted_path_on,
};
pub use runtime::action_manifest_to_spec;
pub use runtime::run_manifest_blocking;
pub use runtime::set_action_runtime;
pub use runtime::set_tasks_factory;
pub use session_dir::{
    invoke_action_in_session_dir_on, list_actions_in_session_dir, ListActionsResponse,
};
pub use summary::{
    invocation_record_summary_value, parse_test_summary_from_process_output, TestSummary,
};
pub use tddy_session_store_api::api::session_actions::{
    classify_session_actions_exit_code, SessionActionsError,
};
pub use tool_gate::{session_action_tools_enabled, SESSION_ACTION_TOOLS_ENV};
pub use validate::{validate_action_arguments_json, validate_authored_manifest};
