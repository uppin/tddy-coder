//! The daemon's [`GitKeyGate`]: n1's key loader, run as the operation's OS user on the daemon host
//! (`#key-unlock` 5/7).
//!
//! Here rather than in `tddy-worktree-service`, which owns the port: the OS-user shell lives in
//! `tddy-spawn`, which that crate must stay below.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key::{KeyLoading, OperatorPassphrase, SshDestination};
use tddy_worktree_service::git_key_gate::{GitKeyGate, KeyAsking};

/// Resolves the ssh-agent socket of an OS user (`clone_ssh_env::agent_socket_for`).
pub type AgentSocketFor = Arc<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send + Sync>;

/// Settles a key with `tddy_ssh_key::settle_key_for_ssh_host` over an `OsUserShell` for the
/// operation's OS user: [`KeyAsking::Caller`] asks through `asker`, [`KeyAsking::Nobody`] fails
/// fast with the refusal's text.
pub struct SettlingGitKeyGate {
    pub backend: SpawnBackendChoice,
    pub agent_socket_for: AgentSocketFor,
    pub asker: Arc<dyn OperatorPassphrase>,
    pub loading: KeyLoading,
}

#[async_trait]
impl GitKeyGate for SettlingGitKeyGate {
    async fn settle(
        &self,
        os_user: &str,
        destination: &SshDestination,
        asking: KeyAsking,
    ) -> Result<(), String> {
        // TODO(daemon-git-key): implement
        let _ = (os_user, destination, asking);
        todo!("daemon-git-key: SettlingGitKeyGate::settle")
    }
}
