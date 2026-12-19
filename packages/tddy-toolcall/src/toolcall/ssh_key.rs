//! `ssh-key`: an agent's git asking its session's host to make the SSH key for a destination
//! usable — the operator is asked for a locked key's passphrase on the host, and the key is loaded
//! into the OS user's agent there (`#key-unlock` 4/7).
//!
//! Nothing secret crosses this socket in either direction. The request names where ssh is going;
//! the response says only whether ssh may now run. The passphrase is answered in the operator's
//! browser, decrypted on the host, and handed to `ssh-add` on its stdin — never to the agent.

use std::path::Path;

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

/// Ask the session host listening on `socket` to make the key for `request` usable, and wait for
/// its answer — as long as the operator takes, up to the host's mid-session wait.
///
/// With no socket there is no host to ask: [`SshKeyResponse::Refused`], saying so.
pub async fn request_ssh_key(socket: Option<&Path>, request: &SshKeyRequest) -> SshKeyResponse {
    use super::dispatch_toolcall;

    let Some(socket) = socket else {
        return SshKeyResponse::Refused {
            reason: "TDDY_SOCKET is not set, so there is no session host to ask to unlock the \
                     SSH key; the agent's git over SSH only works in a managed session"
                .to_string(),
        };
    };
    let body = serde_json::json!({
        "type": "ssh-key",
        "host": request.host,
        "options": request.options,
    });
    match dispatch_toolcall(socket, body).await {
        Ok(response) => {
            if response.get("outcome").is_some() {
                return match serde_json::from_value(response) {
                    Ok(answer) => answer,
                    Err(e) => SshKeyResponse::Refused {
                        reason: format!(
                            "the session host sent an unrecognised answer to ssh-key: {e}"
                        ),
                    },
                };
            }
            match response["status"].as_str() {
                Some("error") => SshKeyResponse::Refused {
                    reason: response["message"]
                        .as_str()
                        .filter(|message| !message.is_empty())
                        .unwrap_or("the session host refused to unlock the SSH key")
                        .to_string(),
                },
                _ => SshKeyResponse::Refused {
                    reason: "the session host sent an unrecognised answer to ssh-key".to_string(),
                },
            }
        }
        Err(e) => SshKeyResponse::Refused {
            reason: format!("could not ask the session host to unlock the SSH key: {e}"),
        },
    }
}
