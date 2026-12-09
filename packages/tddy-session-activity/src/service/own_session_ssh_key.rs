//! `SettleOwnSshKey`: an agent's git over SSH on a target asking for its key (`#key-unlock` 7/7).
//!
//! The caller is `tddy-tools git-ssh`, run by a target session's agent, authenticated exactly as
//! `RenameOwnSession` is (the session-type check, then the `hook_token` comparison), so an agent can
//! settle a key for its own session and no other. The settling itself is the host's
//! ([`OwnSessionSshKeys`]): it reaches the session's target and asks the session's owner.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::toolcall::{SshKeyRequest, SshKeyResponse};
use tddy_rpc::{Response, Status};
use tddy_service::proto::activity::{SettleOwnSshKeyRequest, SettleOwnSshKeyResponse};

use crate::service::ActivityServiceImpl;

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

impl ActivityServiceImpl {
    /// Authenticate the caller as the session's own agent, then settle the key through the host.
    pub(super) async fn settle_own_ssh_key_impl(
        &self,
        req: SettleOwnSshKeyRequest,
    ) -> Result<Response<SettleOwnSshKeyResponse>, Status> {
        // TODO(target-git-key): implement
        let _ = req;
        todo!("target-git-key: SettleOwnSshKey")
    }
}
