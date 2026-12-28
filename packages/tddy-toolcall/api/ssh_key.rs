//! The `ssh-key` request, response and handler port. Nothing secret crosses in either direction.

use async_trait::async_trait;
use serde::{Deserialize, Serialize};

/// Where the agent's ssh is going, as git invoked it: the host and the options placed before it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SshKeyRequest {
    pub host: String,
    pub options: Vec<String>,
}

/// Whether ssh may now run. No variant carries a secret.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "outcome", rename_all = "snake_case")]
pub enum SshKeyResponse {
    /// The key opens on its own, is already in the agent, or was just loaded: run ssh in batch mode.
    Ready {
        /// The OS user's settled ssh-agent socket on the daemon host, when the host settled
        /// through an agent and the wrapper should export `SSH_AUTH_SOCK` before running ssh.
        /// `None` for passphraseless keys or target sessions whose agent socket is already pinned.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        agent_socket: Option<String>,
    },
    /// The key cannot be made usable, and why — the key, the host and the fix, never a secret.
    Refused { reason: String },
    /// The operator did not answer within the wait.
    Expired,
    /// The operator cancelled the prompt.
    Cancelled,
}

impl SshKeyResponse {
    /// Ready with no explicit `SSH_AUTH_SOCK` override (passphraseless key or target session).
    #[must_use]
    pub fn ready() -> Self {
        Self::Ready { agent_socket: None }
    }

    /// Ready with the settled daemon-host `SSH_AUTH_SOCK` path.
    #[must_use]
    pub fn ready_with_agent(agent_socket: impl Into<String>) -> Self {
        Self::Ready {
            agent_socket: Some(agent_socket.into()),
        }
    }
}

/// Answers a session's `ssh-key` requests: the session's host, asking the session's owner.
#[async_trait]
pub trait SshKeyHandler: Send + Sync {
    async fn ssh_key(&self, request: SshKeyRequest) -> SshKeyResponse;
}
