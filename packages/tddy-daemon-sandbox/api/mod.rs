//! The interface of `tddy-daemon-sandbox`: values and ports only — no state, no spawn.

use std::sync::Arc;

use tddy_sandbox_api::api::{PlanMaterializer, SandboxError, SandboxHandle, SandboxPlan};

pub mod workspace_jail;
pub use workspace_jail::{
    ToolDispatchOutcome, WorkspaceJails, WorkspaceSandbox, WorkspaceSandboxProvisioner,
    WorkspaceSandboxSpec,
};

/// A resource whose lifetime is tied to a sandbox session and whose cleanup happens on `Drop`.
///
/// The daemon's managed-workflow wiring is the only implementor: a per-session toolcall listener
/// plus its workflow controller, held by the session's state purely so the listener's AF_UNIX
/// socket is unlinked when the session ends. Nothing in the sandbox crate ever calls it.
///
/// It is a trait rather than the concrete type because `ManagedWorkflow` stays in `tddy-daemon`,
/// which depends on the sandbox crate — naming it here would be a cycle. Dropping a
/// `Box<dyn SessionScopedResource>` runs the concrete type's drop glue through the vtable, so the
/// cleanup that happens is exactly the one that happened before the type was erased.
pub trait SessionScopedResource: Send + Sync {}

/// Where the jail runner records its pid so a later daemon can tear down an orphaned process.
pub const RUNNER_PID_FILE: &str = "runner.pid";

/// Whether this host has a sandbox backend that can hold a workspace jail.
///
/// Both backends that exist — Seatbelt and cgroups+namespaces — can. Anywhere else the answer is a
/// refusal rather than a quiet fallback to running the tools on the bare host: a session that came
/// up unconfined is indistinguishable from the one that was asked for.
#[cfg(any(target_os = "macos", target_os = "linux"))]
pub fn workspace_sandbox_platform_support() -> Result<(), SandboxError> {
    Ok(())
}

#[cfg(not(any(target_os = "macos", target_os = "linux")))]
pub fn workspace_sandbox_platform_support() -> Result<(), SandboxError> {
    Err(SandboxError::Unsupported {
        platform: std::env::consts::OS.to_string(),
        message: "platform sandboxes are not available on this OS".to_string(),
    })
}

/// The host's sandbox backends, as the sandbox crate spawns through them.
pub trait SandboxBackend: Send + Sync {
    /// Spawn an already-assembled [`SandboxPlan`] confined on this host.
    fn spawn_plan(
        &self,
        fs: Arc<dyn tddy_fs_contract::Fs>,
        plan: SandboxPlan,
        materializer: &dyn PlanMaterializer,
    ) -> Result<SandboxHandle, SandboxError>;
}

/// No binary has installed a [`SandboxBackend`] in this process.
#[derive(Debug)]
pub struct NoSandboxBackend;

impl std::fmt::Display for NoSandboxBackend {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("no sandbox backend is installed in this process")
    }
}

impl std::error::Error for NoSandboxBackend {}

impl From<NoSandboxBackend> for SandboxError {
    fn from(missing: NoSandboxBackend) -> Self {
        SandboxError::Unsupported {
            platform: std::env::consts::OS.to_string(),
            message: missing.to_string(),
        }
    }
}

/// A [`SandboxBackend`] was already installed in this process.
#[derive(Debug)]
pub struct SandboxBackendAlreadyInstalled;

impl std::fmt::Display for SandboxBackendAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str("a sandbox backend is already installed")
    }
}

impl std::error::Error for SandboxBackendAlreadyInstalled {}
