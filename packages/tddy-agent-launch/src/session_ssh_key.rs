//! A local session's agent asking for its git's SSH key (`#key-unlock` 4/7).
//!
//! The agent's git runs ssh through [`AGENT_GIT_SSH_COMMAND`]. That wrapper sends the session's
//! toolcall socket an `ssh-key` request naming where ssh is going; [`SessionSshKeyHandler`]
//! answers it on the daemon, the way `session_acting_identity`'s handler answers `github-token`.
//! It settles the key as the session's OS user (`tddy_ssh_key::settle_key_for_ssh_host` over
//! `OsUserShell`), asking the session's owner with the mid-session wait and the context
//! `{session, AgentGit}`, and loads the key into that user's agent for the configured lifetime.
//!
//! The prompt it raises is what puts the wait in the owner's inbox (`#key-unlock` 2/7); this module
//! publishes nothing itself.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::toolcall::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key::{KeyLoading, OperatorPassphrase};

/// The `GIT_SSH_COMMAND` a session's agent runs git with: `tddy-tools`, resolved on the agent's
/// `PATH`, as the ssh git calls.
pub const AGENT_GIT_SSH_COMMAND: &str = "tddy-tools git-ssh";

/// The variables that route a session's agent's git over ssh through the wrapper. No askpass
/// helper, URL or token is among them.
#[must_use]
pub fn agent_git_ssh_environment() -> Vec<(String, String)> {
    // TODO(agent-git-key): implement
    todo!("agent-git-key: agent_git_ssh_environment")
}

/// Answers one local session's `ssh-key` requests, for its owner.
pub struct SessionSshKeyHandler {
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
        // TODO(agent-git-key): implement
        let _ = request;
        todo!("agent-git-key: SessionSshKeyHandler::ssh_key")
    }
}
