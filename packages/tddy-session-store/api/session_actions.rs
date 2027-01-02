//! The value types of declarative **session actions**: the parsed manifest, the discovery query
//! and its paginated result, the summary of a run's test output, and the errors manifest
//! parsing and invocation helpers report.
//!
//! The engine over them — parsing from disk, discovery walks, invocation — is
//! `tddy_session_actions::session_actions`, reached through [`SessionActionEngine`].

use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};
use serde_json::Value;
use thiserror::Error;

/// Parsed action manifest (`actions/<name>.yaml`).
///
/// Unknown top-level YAML keys are rejected per PRD schema-evolution rules (`deny_unknown_fields`).
/// `summary` and `architecture` default to empty when absent: discovery must still list a manifest
/// that names only its `id`, `version` and `command`.
#[derive(Debug, Clone, Deserialize, Serialize, PartialEq, Eq)]
#[serde(deny_unknown_fields)]
pub struct ActionManifest {
    pub version: u32,
    pub id: String,
    #[serde(default)]
    pub summary: String,
    #[serde(default)]
    pub architecture: String,
    pub command: Vec<String>,
    #[serde(default)]
    pub input_schema: Option<Value>,
    #[serde(default)]
    pub output_schema: Option<Value>,
    #[serde(default)]
    pub result_kind: Option<String>,
    #[serde(default)]
    pub output_path_arg: Option<String>,
}

/// Flat filter and pagination parameters for action discovery.
#[derive(Debug, Clone, Default)]
pub struct DiscoveryQuery {
    /// Only return actions whose relative path starts with this prefix
    /// (e.g. `"packages/foo"` to scope to one package).
    pub path_prefix: Option<String>,
    /// Case-insensitive substring filter applied to the action `id` or `summary`.
    pub query: Option<String>,
    /// Maximum number of actions to return (pagination window). `None` returns all matches.
    pub limit: Option<usize>,
    /// Zero-based offset into the sorted, filtered result set.
    pub offset: usize,
}

/// Paginated result of an action discovery call.
#[derive(Debug, Clone)]
pub struct ActionListResult {
    /// Actions in the current page (sorted ascending by `path`).
    pub actions: Vec<ActionSummary>,
    /// Total number of matching actions before pagination.
    pub total: usize,
}

/// Summary of one discovered action manifest.
#[derive(Debug, Clone, Serialize, PartialEq, Eq)]
pub struct ActionSummary {
    /// Manifest-declared identifier (display / legacy invocation).
    pub id: String,
    /// One-line human description from the manifest `summary` field.
    pub summary: String,
    pub has_input_schema: bool,
    pub has_output_schema: bool,
    /// Relative path under the discovery root, without extension.
    /// Use this as `--action <path>` for invocation.
    /// Example: `packages/foo/build` (store root) or `run-tests` (session overlay).
    pub path: String,
}

/// Discovers the action manifests of a repository and a session.
pub trait ActionSummaryLister: Send + Sync {
    /// Discover, filter, and paginate the manifests of the per-repo store under `tddy_data_dir`
    /// (keyed by `repo_root`) and of the session overlay under `session_dir`.
    fn list_action_summaries(
        &self,
        session_dir: Option<&Path>,
        repo_root: Option<&Path>,
        tddy_data_dir: &Path,
        query: &DiscoveryQuery,
    ) -> Result<ActionListResult, SessionActionsError>;
}

/// Lists and runs the actions of a repository and a session.
pub trait SessionActionEngine: ActionSummaryLister {
    /// Resolve `action_id` in the per-repo store under `tddy_data_dir` (keyed by `repo_root`), then
    /// in the session overlay under `session_dir`; validate `data_json`; run it; return its record.
    fn invoke_action(
        &self,
        session_dir: Option<&Path>,
        repo_root: Option<&Path>,
        tddy_data_dir: &Path,
        action_id: &str,
        data_json: &str,
    ) -> Result<Value, SessionActionsError>;
}

/// The `list-actions` JSON response: a page of summaries plus the paging coordinates it answers.
#[derive(Debug, Serialize)]
pub struct ListActionsResponse {
    pub actions: Vec<ActionSummary>,
    pub total: usize,
    pub offset: usize,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub limit: Option<usize>,
}

/// The session actions reached from a session directory alone, when there is no host to relay to.
pub trait SessionDirActions: Send + Sync {
    /// List the actions discoverable from `session_dir`, paged by `query`.
    fn list_actions_in_session_dir(
        &self,
        session_dir: &Path,
        query: &DiscoveryQuery,
    ) -> Result<ListActionsResponse, SessionActionsError>;

    /// Invoke `action_id` with `data_json` against the actions discoverable from `session_dir`.
    fn invoke_action_in_session_dir(
        &self,
        session_dir: &Path,
        action_id: &str,
        data_json: &str,
    ) -> Result<Value, SessionActionsError>;

    /// Parse, bound and check an authored manifest before a host round trip is spent on it.
    fn prevalidate_manifest_yaml(&self, yaml: &str) -> Result<ActionManifest, String>;
}

/// Parsed quantitative test summary aligned with cargo's "test result: …" line.
#[derive(Debug, Clone, PartialEq, Eq, Default)]
pub struct TestSummary {
    pub passed: u64,
    pub failed: u64,
    pub skipped: u64,
}

/// Errors for session action manifests and invocation helpers.
#[derive(Debug, Error)]
pub enum SessionActionsError {
    #[error("session actions: I/O ({0})")]
    Io(#[from] std::io::Error),

    #[error("session actions: invalid manifest YAML ({0})")]
    ManifestYaml(#[from] serde_yaml::Error),

    #[error("session actions: missing actions directory under {0}")]
    MissingActionsDir(PathBuf),

    #[error("session actions: {0}")]
    ArgumentsViolateSchema(String),

    #[error("session actions: invalid manifest input_schema shape ({0})")]
    InvalidSchemaShape(String),

    #[error(
        "session actions: invalid path binding ({purpose}): `{}` is outside session tree or declared repo",
        path
    )]
    PathOutsideAllowlist { path: String, purpose: &'static str },

    #[error("session actions: invalid path ({purpose}): {reason}")]
    PathTraversalAttempt {
        purpose: &'static str,
        reason: String,
    },

    #[error("session actions: host architecture `{requested}` does not match this host ({host})")]
    ArchitectureMismatch { requested: String, host: String },

    #[error(
        "session actions: manifest `command` must name a non-empty program as the first element"
    )]
    EmptyCommand,

    #[error("session actions: could not parse cargo-style test totals from command output")]
    TestSummaryParseFailed,

    #[error("session actions: unknown action id `{0}`")]
    UnknownActionId(String),

    #[error("session actions: invalid `--data` JSON ({0})")]
    InvalidInvokeJson(String),

    #[error("session actions: changeset read failed ({0})")]
    ChangesetRead(String),

    #[error("session actions: manifest program `{program}` ({detail})")]
    CommandSpawn { program: String, detail: String },

    #[error(
        "session actions: no task source injected — the program's wiring must call \
         set_tasks_factory before the first session action runs"
    )]
    TasksNotInjected,

    #[error(
        "session actions: no action runtime injected — the program's wiring must call set_action_runtime before the first session action runs"
    )]
    ActionRuntimeNotInjected,
}

/// Map a `SessionActionsError` to the appropriate CLI exit code.
///
/// Exit code 3 signals a caller error (bad arguments / schema / path) rather than a runtime
/// fault, matching the contract documented in the `invoke-action` PRD.
pub fn classify_session_actions_exit_code(e: &SessionActionsError) -> i32 {
    match e {
        SessionActionsError::ArgumentsViolateSchema(_)
        | SessionActionsError::InvalidSchemaShape(_)
        | SessionActionsError::PathOutsideAllowlist { .. }
        | SessionActionsError::PathTraversalAttempt { .. }
        | SessionActionsError::InvalidInvokeJson(_) => 3,
        _ => 1,
    }
}
