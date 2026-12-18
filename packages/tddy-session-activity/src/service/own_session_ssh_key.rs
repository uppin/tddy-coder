//! `SettleOwnSshKey`: an agent's git over SSH on a target asking for its key (`#key-unlock` 7/7).
//!
//! The caller is `tddy-tools git-ssh`, run by a target session's agent, authenticated exactly as
//! `RenameOwnSession` is (the session-type check, then the `hook_token` comparison), so an agent can
//! settle a key for its own session and no other. The settling itself is the host's
//! ([`OwnSessionSshKeys`]): it reaches the session's target and asks the session's owner.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_coding_agent_specs::Capability;
use tddy_core::toolcall::{SshKeyRequest, SshKeyResponse};
use tddy_rpc::{Response, Status};
use tddy_service::proto::activity::{
    OwnSshKeyOutcome, SettleOwnSshKeyRequest, SettleOwnSshKeyResponse,
};

use super::operator_notifications::hook_token_matches;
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
        let (_, session_dir) = self.hook_session_dir(&req.os_user, &req.session_id)?;
        let meta = self.hook_session(&session_dir)?;

        // `operator_notify` is the capability a launch exports the environment `tddy-tools` reads
        // under; refused before the credential, as the notification is, so a command run in a
        // session of the wrong type is told that rather than that its token is bad.
        let session_type = meta.session_type.as_deref().unwrap_or("");
        if !self.session_offers(session_type, Capability::OperatorNotify) {
            return Err(Status::failed_precondition(format!(
                "session_type {session_type:?} is not an agent session that declares operator_notify"
            )));
        }
        if !hook_token_matches(meta.hook_token.as_deref(), &req.hook_token) {
            return Err(Status::permission_denied("invalid hook_token"));
        }

        let Some(keys) = self.own_session_ssh_keys.as_ref() else {
            return Err(Status::failed_precondition(
                "this host cannot settle a session's SSH key for its agent's git",
            ));
        };
        let answer = keys
            .settle(
                &req.os_user,
                &req.session_id,
                SshKeyRequest {
                    host: req.host,
                    options: req.options,
                },
            )
            .await;
        let (outcome, reason, agent_socket) = match answer {
            SshKeyResponse::Ready { agent_socket: _ } => {
                // TODO(n1): implement — forward agent_socket on SettleOwnSshKeyResponse
                (OwnSshKeyOutcome::Ready, String::new(), String::new())
            }
            SshKeyResponse::Refused { reason } => {
                (OwnSshKeyOutcome::Refused, reason, String::new())
            }
            SshKeyResponse::Expired => (OwnSshKeyOutcome::Expired, String::new(), String::new()),
            SshKeyResponse::Cancelled => {
                (OwnSshKeyOutcome::Cancelled, String::new(), String::new())
            }
        };
        Ok(Response::new(SettleOwnSshKeyResponse {
            outcome: outcome as i32,
            reason,
            agent_socket,
        }))
    }
}
