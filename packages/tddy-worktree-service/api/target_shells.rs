//! The port that gives the shell of a session's target.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_changeset_api::api::session_target::SessionTarget;
use tddy_remote_shell_api::api::RemoteShell;
use tddy_rpc::Status;

/// The shell of a session's target, resolved for `subject` — who the calling session's token
/// resolved to, the owner of the vault a Coder target's account is read from (as
/// `CoderCredentialSource::credentials_for`'s `subject`).
#[async_trait]
pub trait TargetShells: Send + Sync {
    /// The shell that reaches `target`. A target that cannot be reached now — a locked Coder
    /// vault, an unknown account — is an error whose message says why.
    async fn shell_for(
        &self,
        target: &SessionTarget,
        subject: &str,
    ) -> Result<Arc<dyn RemoteShell>, Status>;
}
