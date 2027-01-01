//! Settling a session's SSH key for its agent's git.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_toolcall_api::api::{SshKeyRequest, SshKeyResponse};

/// Settles a session's key on the machine its agent runs on, asking the session's owner.
#[async_trait]
pub trait OwnSessionSshKeys: Send + Sync {
    async fn settle(
        &self,
        os_user: &str,
        session_id: &str,
        request: SshKeyRequest,
    ) -> SshKeyResponse;
}

/// The shared handle the service holds.
pub type SharedOwnSessionSshKeys = Arc<dyn OwnSessionSshKeys>;
