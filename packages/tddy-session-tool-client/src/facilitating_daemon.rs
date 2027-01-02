//! The connection to the session's **facilitating** daemon, and the identity its requests carry.
//!
//! One place, because the roster stream and the conversation RPCs must reach the same daemon over
//! the same transport: a stream that followed one daemon's roster while conversations opened on
//! another would resolve agent ids against a roster nobody was serving.
//!
//! The in-jail transport is not this module's choice — `detect_session_tool_transport` made it at
//! spawn. What is here is which of those transports can carry an RPC to the daemon at all, and what
//! envelope it needs: the sandbox socket identifies the session by the connection itself, while a
//! remote daemon resolves `session_id` against its own sessions base and authenticates
//! `session_token`, so an empty envelope there would find no session and no user.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_session_tool_client_api::api::{
    ConversationWorktrees, FacilitatingDaemon, SessionToolClient,
};

use crate::daemon_http_rpc::DaemonHttpRpcClient;
use crate::{
    ConversationWorktreeOp, SessionExecToolAnswer, SessionToolEnvelope, SessionToolTransport,
};

/// The [`FacilitatingDaemon`] and [`SessionToolClient`] of a `tddy-tools` process: the transport its
/// spawn environment names.
pub struct SessionToolFacilitatingDaemon;

#[async_trait]
impl ConversationWorktrees for SessionToolFacilitatingDaemon {
    async fn conversation_worktree(
        &self,
        conversation_id: &str,
        op: ConversationWorktreeOp,
    ) -> String {
        crate::conversation_worktree(conversation_id, op).await
    }

    async fn sync_conversation_worktree(&self, conversation_id: &str) -> String {
        crate::sync_conversation_worktree(conversation_id).await
    }

    async fn reset_conversation_worktree(
        &self,
        conversation_id: &str,
        commit: Option<&str>,
    ) -> String {
        crate::reset_conversation_worktree(conversation_id, commit).await
    }

    async fn diff_conversation_worktree(
        &self,
        conversation_id: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> String {
        crate::diff_conversation_worktree(conversation_id, from, to).await
    }

    async fn pull_conversation_range(
        &self,
        conversation_id: &str,
        from: Option<&str>,
        to: Option<&str>,
        already_pulled: &[String],
    ) -> String {
        crate::pull_conversation_range(conversation_id, from, to, already_pulled).await
    }
}

#[async_trait]
impl SessionToolClient for SessionToolFacilitatingDaemon {
    async fn dispatch_session_tool(&self, tool_name: &str, args: serde_json::Value) -> String {
        crate::dispatch_session_tool(tool_name, args).await
    }

    async fn dispatch_conversation_tool(
        &self,
        conversation_id: &str,
        tool_name: &str,
        args: serde_json::Value,
    ) -> String {
        crate::dispatch_conversation_tool(conversation_id, tool_name, args).await
    }

    async fn session_exec_tool_answer(&self) -> SessionExecToolAnswer {
        crate::session_exec_tool_answer().await
    }

    async fn request_approval(
        &self,
        conversation_id: &str,
        tool_name: &str,
        input: &serde_json::Value,
    ) -> Result<bool, String> {
        crate::request_approval(conversation_id, tool_name, input).await
    }
}

#[async_trait]
impl FacilitatingDaemon for SessionToolFacilitatingDaemon {
    fn detect_transport(&self) -> Option<SessionToolTransport> {
        crate::detect_session_tool_transport()
    }

    /// The sandbox socket gets a connection of its **own** per caller: it opens a fresh `UnixStream`
    /// per dispatch, and a stream held for the process lifetime must not be torn down with a tool
    /// call's. Over LiveKit the room session is shared and cached, as every other call over it is.
    async fn connect(
        &self,
        transport: &SessionToolTransport,
    ) -> Result<(Arc<dyn tddy_rpc::RpcClientTransport>, SessionToolEnvelope), String> {
        match transport {
            SessionToolTransport::SandboxIpc { socket_path } => {
                let client = crate::connect_sandbox_ipc(socket_path).await?;
                // The socket identifies the session to the sandbox-runner, as it does for every tool
                // call over it, so the envelope stays empty.
                Ok((client, SessionToolEnvelope::default()))
            }
            SessionToolTransport::LiveKit {
                url,
                room,
                token,
                server_identity,
                session_id,
                session_token,
                daemon_instance_id,
            } => {
                let key = crate::LiveKitRoomKey {
                    url: url.clone(),
                    room: room.clone(),
                    token: token.clone(),
                    server_identity: server_identity.clone(),
                };
                let session = crate::livekit_session(&key).await?;
                if !session.peer_present() {
                    return Err(format!(
                        "daemon \"{server_identity}\" is not in room \"{room}\""
                    ));
                }
                Ok((
                    Arc::clone(session.transport()),
                    SessionToolEnvelope {
                        session_id: session_id.clone(),
                        session_token: session_token.clone(),
                        daemon_instance_id: daemon_instance_id.clone(),
                    },
                ))
            }
            // A full `tddy-rpc` client, so unlike the HTTP relay this one *can* carry the roster and
            // conversation RPCs — the same framing the sandbox socket uses, differing only in that the
            // envelope has to be carried: an agent running beside the jail is not identified by the
            // connection the way an in-jail one is.
            SessionToolTransport::DaemonUds {
                socket_path,
                session_id,
                session_token,
                daemon_instance_id,
            } => {
                let client = crate::connect_sandbox_ipc(socket_path).await?;
                Ok((
                    client,
                    SessionToolEnvelope {
                        session_id: session_id.clone(),
                        session_token: session_token.clone(),
                        daemon_instance_id: daemon_instance_id.clone(),
                    },
                ))
            }
            // The relay's `/rpc` is a Connect endpoint, so the same proto framing reaches it. Each
            // request names the daemon it is for by `daemon_instance_id`, which the relay forwards.
            SessionToolTransport::DaemonHttp {
                session_id,
                daemon_url,
                session_token,
                daemon_instance_id,
            } => Ok((
                Arc::new(DaemonHttpRpcClient::new(daemon_url.clone())),
                SessionToolEnvelope {
                    session_id: session_id.clone(),
                    session_token: session_token.clone(),
                    daemon_instance_id: daemon_instance_id.clone(),
                },
            )),
            // Refused rather than served over a second transport: an `IncompleteLiveKit` environment is
            // a split session whose variables are broken, where a stray relay would answer from the
            // wrong host.
            SessionToolTransport::IncompleteLiveKit { missing } => Err(format!(
                "a LiveKit environment is set but {} is empty or unset",
                missing.join(", ")
            )),
        }
    }
}
