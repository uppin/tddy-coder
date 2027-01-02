//! The [`ToolcallClient`] over the session's toolcall socket.

use std::path::Path;
use std::sync::Arc;

use async_trait::async_trait;
use tddy_fs_contract::Fs;

use crate::api::client::ToolcallClient;
use crate::api::ssh_key::{SshKeyRequest, SshKeyResponse};

use super::{dispatch_toolcall, request_github_token_from_session, request_ssh_key};

/// Asks the session's host over its socket, reading the session's token source through `fs`.
pub struct SocketToolcallClient {
    fs: Arc<dyn Fs>,
}

impl SocketToolcallClient {
    pub fn new(fs: Arc<dyn Fs>) -> Self {
        Self { fs }
    }
}

#[async_trait]
impl ToolcallClient for SocketToolcallClient {
    async fn dispatch(
        &self,
        socket_path: &Path,
        request: serde_json::Value,
    ) -> Result<serde_json::Value, String> {
        dispatch_toolcall(socket_path, request).await
    }

    async fn request_ssh_key(
        &self,
        socket: Option<&Path>,
        request: &SshKeyRequest,
    ) -> SshKeyResponse {
        request_ssh_key(socket, request).await
    }

    async fn session_github_token(&self) -> Result<String, String> {
        request_github_token_from_session(&*self.fs).await
    }
}
