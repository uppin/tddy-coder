//! A target session's agent asking for its git's SSH key mid-session (`#key-unlock` 7/7).
//!
//! The key a target session's git uses is checked at start and resume (#1104), but it can leave the
//! target's agent later: its lifetime ends, the target restarts its agent, someone runs
//! `ssh-add -D`. The agent's git reaches ssh through `tddy-tools git-ssh`, which asks the session's
//! daemon (`SettleOwnSshKey`). [`TargetSshKeyHandler`] answers it: it settles the key **on the
//! target** with n1's loader, asking the session's owner with the mid-session wait and the context
//! `{session, AgentGit}`, and loads it into the target's agent with `ssh-add -t <lifetime>`.
//!
//! A session that forwards the operator's agent is never checked (#1102).

use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::toolcall::{SshKeyHandler, SshKeyRequest, SshKeyResponse};
use tddy_remote_shell::RemoteShell;
use tddy_ssh_key::{KeyLoading, OperatorPassphrase};

/// Answers one target session's `ssh-key` requests, for its owner.
pub struct TargetSshKeyHandler {
    /// The GitHub user who owns the session: the one asked.
    pub owner: String,
    pub session_id: String,
    /// The session's target, where the key and the agent are.
    pub target_shell: Arc<dyn RemoteShell>,
    pub asker: Arc<dyn OperatorPassphrase>,
    /// The lifetime, and `KeySite::Target`.
    pub loading: KeyLoading,
}

#[async_trait]
impl SshKeyHandler for TargetSshKeyHandler {
    async fn ssh_key(&self, request: SshKeyRequest) -> SshKeyResponse {
        // TODO(target-git-key): implement
        let _ = request;
        todo!("target-git-key: TargetSshKeyHandler::ssh_key")
    }
}
