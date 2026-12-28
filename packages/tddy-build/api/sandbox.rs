//! The hermetic-action port (`#agent-tools 4/12`).
//!
//! Product doc: `docs/ft/build/tddy-build.md` § Hermetic actions.
//!
//! An action with `sandbox: true` — or every action of a `--hermetic` run — is not spawned by the
//! executor itself. It is handed to an [`ActionSandbox`], which runs it in a jail where:
//!
//! - the action's inputs are read-only;
//! - its declared outputs ([`ActionSpec::outputs`]) are the only writable paths;
//! - its tool closure is the only set of executables beyond the jail's baseline;
//! - its network is the lowering of that closure's `network:` sections.
//!
//! It is a port so the engine stays free of sandbox crates: the implementation is
//! `tddy_daemon_sandbox::build_action_sandbox::DaemonActionSandbox`, wired by the binaries that
//! run builds.

use futures::future::BoxFuture;
use tddy_actions_api::api::tool::ResolvedTool;
use tddy_actions_api::api::ActionSpec;

use crate::api::error::BuildError;

/// What running one action produced.
#[derive(Debug, Clone, serde::Serialize)]
pub struct ActionOutcome {
    pub action_id: String,
    /// True when the action was served from cache (not executed).
    pub cached: bool,
    pub exit_code: i32,
    /// The resolved argv (also populated on `dry_run`).
    pub argv: Vec<String>,
    pub stdout: String,
    pub stderr: String,
}

/// Runs one build action hermetically.
pub trait ActionSandbox: Send + Sync {
    /// Run `spec` confined to its inputs, its outputs and `tools` — the resolved closure of the
    /// action's `tool_dep_ids`, deps before dependents. An action the jail stops (an undeclared
    /// write, an undeclared exec) is an `Ok` outcome with a non-zero exit and the refusal in its
    /// `stderr`; `Err` is reserved for a jail that could not be started at all.
    fn run<'a>(
        &'a self,
        spec: &'a ActionSpec,
        tools: &'a [ResolvedTool],
    ) -> BoxFuture<'a, Result<ActionOutcome, BuildError>>;
}
