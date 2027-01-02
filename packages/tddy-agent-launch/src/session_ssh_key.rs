//! A local session's agent asking for its git's SSH key (`#key-unlock` 4/7).
//!
//! The agent's git runs ssh through [`AGENT_GIT_SSH_COMMAND`]. That wrapper sends the session's
//! toolcall socket an `ssh-key` request naming where ssh is going; [`SessionSshKeyHandler`]
//! answers it on the daemon, the way `session_acting_identity`'s handler answers `github-token`.
//! It settles the key as the session's OS user (through the `KeySettler` port, over
//! `OsUserShell`), asking the session's owner with the mid-session wait and the context
//! `{session, AgentGit}`, and loads the key into that user's agent for the configured lifetime.
//!
//! The prompt it raises is what puts the wait in the owner's inbox (`#key-unlock` 2/7); this module
//! publishes nothing itself.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::toolcall::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key_api::api::{
    GitKey, KeyLoading, KeyOperation, KeyPrompting, KeyRefusal, KeySettler, OperatorPassphrase,
    PromptContext, PromptWait, SshDestination,
};

/// The `GIT_SSH_COMMAND` a session's agent runs git with: `tddy-tools`, resolved on the agent's
/// `PATH`, as the ssh git calls.
pub const AGENT_GIT_SSH_COMMAND: &str = "tddy-tools git-ssh";

/// The variables that route a session's agent's git over ssh through the wrapper. No askpass
/// helper, URL or token is among them.
#[must_use]
pub fn agent_git_ssh_environment() -> Vec<(String, String)> {
    vec![(
        "GIT_SSH_COMMAND".to_string(),
        AGENT_GIT_SSH_COMMAND.to_string(),
    )]
}

/// Answers one local session's `ssh-key` requests, for its owner.
pub struct SessionSshKeyHandler {
    /// What settles the key.
    pub key_settler: Arc<dyn KeySettler>,
    /// The filesystem the session's records are read through.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    /// The GitHub user who owns the session: the one asked.
    pub owner: String,
    /// The OS user the session's agent runs as: whose agent and keys these are.
    pub os_user: String,
    pub session_id: String,
    /// How the host runs commands as `os_user`.
    pub backend: SpawnBackendChoice,
    /// The user's ssh-agent, as the daemon resolved it.
    pub agent_socket: Option<std::path::PathBuf>,
    pub asker: Arc<dyn OperatorPassphrase>,
    /// The lifetime and the daemon-host site (the installed `tddy-askpass`).
    pub loading: KeyLoading,
}

#[async_trait]
impl SshKeyHandler for SessionSshKeyHandler {
    async fn ssh_key(&self, request: SshKeyRequest) -> SshKeyResponse {
        let destination = SshDestination::to(request.host).with_options(request.options);
        let mut shell = tddy_spawn::os_user_shell::OsUserShell::new(
            self.os_user.clone(),
            self.backend.clone(),
            self.fs.clone(),
        );
        if let Some(socket) = &self.agent_socket {
            shell = shell.with_agent_socket(socket);
        }
        let prompting = KeyPrompting::AskOperator {
            operator: &self.owner,
            asker: &*self.asker,
            wait: PromptWait::MidSession,
            context: PromptContext {
                session_id: Some(self.session_id.clone()),
                operation: KeyOperation::AgentGit,
            },
        };
        match self
            .key_settler
            .settle_key(&shell, &destination, prompting, &self.loading)
            .await
        {
            Ok(GitKey::InAgent { agent, .. } | GitKey::AgentIdentity { agent }) => {
                SshKeyResponse::ready_with_agent(agent)
            }
            Ok(_) => SshKeyResponse::ready(),
            Err(KeyRefusal::Unanswered { .. }) => SshKeyResponse::Expired,
            Err(KeyRefusal::NotAnswered { .. }) => SshKeyResponse::Cancelled,
            Err(refusal) => SshKeyResponse::Refused {
                // The refusal's own words name the machine, the key and the fix — never a secret.
                reason: refusal.to_string(),
            },
        }
    }
}
