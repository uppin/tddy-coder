//! The [`ToolcallClient`] port: what a `tddy-tools` process asks its session's host.

use std::path::Path;

use async_trait::async_trait;

use super::ssh_key::{SshKeyRequest, SshKeyResponse};

/// The client half of the toolcall relay: what a `tddy-tools` process asks its session's host.
#[async_trait]
pub trait ToolcallClient: Send + Sync {
    /// Relay `request` (a `"type"`-discriminated wire object) to the listener at `socket_path`.
    async fn dispatch(
        &self,
        socket_path: &Path,
        request: serde_json::Value,
    ) -> Result<serde_json::Value, String>;
    /// Ask the host at `socket` to settle the key `request` needs.
    async fn request_ssh_key(
        &self,
        socket: Option<&Path>,
        request: &SshKeyRequest,
    ) -> SshKeyResponse;
    /// The GitHub token of the source this process's session names.
    async fn session_github_token(&self) -> Result<String, String>;
}
