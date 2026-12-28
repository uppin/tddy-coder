//! The key-settling port: make the key a destination names usable, without any ssh process ever
//! being given a passphrase.

use async_trait::async_trait;
use tddy_remote_shell_api::api::RemoteShell;

use super::key::{GitKey, KeyLoading, KeyRefusal, SshDestination};
use super::prompt::KeyPrompting;

/// Settles a key: makes the key [`SshDestination`] names usable on the machine `shell` reaches —
/// check it, ask the operator for it when it is locked and `prompting` allows, load it into the
/// machine's agent, check again — and answers the key ssh will authenticate with, or why it
/// cannot be used.
///
/// The loader in `tddy-ssh-key` fills it; its callers — the daemon's key gate, a session's own
/// ssh-key handler — hold it as a port, so they name the loader's work and never its
/// implementation.
#[async_trait]
pub trait KeySettler: Send + Sync {
    /// Make the key `destination` names usable on the machine `shell` reaches, asking the
    /// operator as `prompting` allows and loading it as `loading` names.
    async fn settle_key(
        &self,
        shell: &dyn RemoteShell,
        destination: &SshDestination,
        prompting: KeyPrompting<'_>,
        loading: &KeyLoading,
    ) -> Result<GitKey, KeyRefusal>;
}
