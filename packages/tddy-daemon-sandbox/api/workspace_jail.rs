//! The jail a sandboxed `workspace` session runs its tools in, as its callers know it: a live
//! jail, what builds one, what it is built over, and the jails a host holds.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_rpc::Status;
use tddy_sandbox_api::api::SandboxError;
use tddy_service_interface::proto::exec_tools::{ExecuteToolRequest, ExecuteToolResponse};

/// What became of one tool call sent into a jail.
///
/// The two cases are the two different things that can go wrong, and they call for opposite
/// answers: a tool that ran and said no is the caller's business, while a call that never reached
/// a tool leaves the jail unusable and is the daemon's.
pub enum ToolDispatchOutcome {
    /// The tool ran inside the jail and this is what it answered — including when it answered
    /// `is_error`, which is a tool result like any other and says nothing about the jail.
    Ran(ExecuteToolResponse),
    /// The call never reached a tool: the jail could not be spoken to, or did not answer. Carries
    /// what failed, already named after the session, for whoever reports or repairs it.
    ///
    /// The jail is not usable afterwards — see [`WorkspaceSandbox::execute_tool`].
    TransportFailed(String),
}

/// A live jail serving one sandboxed workspace session.
#[async_trait]
pub trait WorkspaceSandbox: Send + Sync {
    /// Run one tool call inside the jail.
    ///
    /// A tool that ran and failed answers `Ran` with `is_error`, exactly as the host tool engine
    /// does; a call that never reached a tool answers `TransportFailed`. The distinction is the
    /// jail's to draw because it is the only layer that knows which happened — and it exists for
    /// exactly one caller decision, whether to rebuild the jail: a dead jail refuses every call
    /// for the rest of the session, while a failing command is ordinary traffic on a healthy one
    /// (`docs/ft/daemon/remote-codebase-mode.md` § Workspace tool sandbox).
    ///
    /// It is **not** a licence to treat the two differently anywhere else. `TransportFailed` is
    /// still a failure the caller must report; the one thing it must never become is a reason to
    /// run the call on the host worktree the session was jailed away from.
    ///
    /// A jail that answers `TransportFailed` stays failed: the call is not retried in the same
    /// jail, because a channel that lost its answer would match the next response to the wrong
    /// request. Repair means replacing the jail, not reviving its channel.
    async fn execute_tool(&self, req: &ExecuteToolRequest) -> ToolDispatchOutcome;

    /// Tear the jail down. Idempotent: a jail already stopped stays stopped.
    fn stop(&self);
}

/// The session a jail is being built for.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkspaceSandboxSpec {
    pub session_id: String,
    /// The session's directory on this host — the jail's own artifacts live under it, so deleting
    /// the session takes the jail's scratch, profile and egress with it.
    pub session_dir: PathBuf,
    /// The checkout the jail holds, and the only thing of this host that is inside it.
    pub worktree_path: PathBuf,
}

/// Builds the jail a sandboxed workspace session dispatches through.
#[async_trait]
pub trait WorkspaceSandboxProvisioner: Send + Sync {
    async fn provision(
        &self,
        spec: &WorkspaceSandboxSpec,
    ) -> Result<Arc<dyn WorkspaceSandbox>, SandboxError>;
}

/// The workspace jails a host holds, by the session each one serves.
#[async_trait]
pub trait WorkspaceJails: Send + Sync {
    /// Build the jail of `spec`'s session and hold it under that session's id. A jail that will not
    /// come up is the error, and nothing is held.
    async fn provision(&self, spec: &WorkspaceSandboxSpec) -> Result<(), Status>;
    /// The jail held for `session_id`.
    async fn get(&self, session_id: &str) -> Option<Arc<dyn WorkspaceSandbox>>;
    /// Stop holding the jail of `session_id`, and answer with it. The caller stops it.
    async fn remove(&self, session_id: &str) -> Option<Arc<dyn WorkspaceSandbox>>;
}
