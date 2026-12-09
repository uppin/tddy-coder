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
    Ready,
    /// The key cannot be made usable, and why — the key, the host and the fix, never a secret.
    Refused { reason: String },
    /// The operator did not answer within the wait.
    Expired,
    /// The operator cancelled the prompt.
    Cancelled,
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
    // TODO(agent-git-key): implement — the `ssh-key` verb over `dispatch_toolcall`.
    let _ = (socket, request);
    todo!("agent-git-key: request_ssh_key")
}
