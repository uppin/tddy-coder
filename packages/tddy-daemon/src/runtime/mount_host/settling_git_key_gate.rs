//! The daemon's [`GitKeyGate`]: n1's key loader, run as the operation's OS user on the daemon host
//! (`#key-unlock` 5/7).
//!
//! Here rather than in `tddy-worktree-service`, which owns the port: the OS-user shell lives in
//! `tddy-spawn`, which that crate must stay below.

use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key::{
    settle_key_for_ssh_host, KeyLoading, KeyPrompting, OperatorPassphrase, PromptContext,
    SshDestination,
};
use tddy_worktree_service::api::git_key_gate::{GitKeyGate, KeyAsking};

/// Resolves the ssh-agent socket of an OS user (`clone_ssh_env::agent_socket_for`).
pub type AgentSocketFor = Arc<dyn Fn(&str) -> Result<Option<PathBuf>, String> + Send + Sync>;

/// Settles a key with `tddy_ssh_key::settle_key_for_ssh_host` over an `OsUserShell` for the
/// operation's OS user: [`KeyAsking::Caller`] asks through `asker`, [`KeyAsking::Nobody`] fails
/// fast with the refusal's text.
pub struct SettlingGitKeyGate {
    /// The filesystem port the shell's spawn records ride on, shared with the daemon.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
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
        let prompting = match &asking {
            // Nobody can answer: the key's refusal is the answer, and no prompt is raised.
            KeyAsking::Nobody => KeyPrompting::FailFast,
            KeyAsking::Caller {
                operator,
                session_id,
                operation,
                wait,
            } => KeyPrompting::AskOperator {
                operator,
                asker: &*self.asker,
                wait: *wait,
                context: PromptContext {
                    session_id: session_id.clone(),
                    operation: *operation,
                },
            },
        };
        let mut shell = tddy_spawn::os_user_shell::OsUserShell::new(
            os_user.to_string(),
            self.backend.clone(),
            std::sync::Arc::clone(&self.fs),
        );
        if let Some(socket) = (self.agent_socket_for)(os_user)? {
            shell = shell.with_agent_socket(socket);
        }
        settle_key_for_ssh_host(&shell, destination, prompting, &self.loading)
            .await
            .map(|_| ())
            // The refusal's own words name the machine, the key and the fix — never a secret.
            .map_err(|refusal| refusal.to_string())
    }
}
