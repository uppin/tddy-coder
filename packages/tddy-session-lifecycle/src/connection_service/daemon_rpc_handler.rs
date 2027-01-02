use futures_util::StreamExt;
use tddy_service_interface::proto::session_agents_svc::{
    CancelAgentConversationRequest, OpenAgentConversationRequest, PromptAgentConversationRequest,
    ReportAgentConversationStateRequest, ResumeAgentConversationRequest,
    StreamSessionAgentsRequest,
};
use tddy_tool_engine_api::api::exec_tool::EXEC_TOOL_SERVICE;
// The calls below are `SessionAgentService` trait methods on the daemon's family-B surface, so the
// trait must be in scope.
use tddy_service_interface::proto::activity::{
    ActivityService as _, ReportAgentActivityRequest, ReportSessionStatusRequest,
};
use tddy_service_interface::proto::session_agents_svc::SessionAgentService as _;

use crate::connection_service::daemon_rpc_handler;
use crate::connection_service::DaemonSessionHost;
use std::sync::Arc;

/// The session a jail's bridge serves, as the daemon resolved it when it built the jail.
pub(crate) struct BoundJailSession {
    pub(crate) session_id: String,
    /// `<the session owner's sessions base>/sessions/<session_id>`.
    pub(crate) session_dir: std::path::PathBuf,
}

impl BoundJailSession {
    /// The sessions base the jail's session lives in — `session_dir` is
    /// `<base>/sessions/<session_id>` — where its orchestrator's records and the project's stack
    /// store are read; `None` for a directory not laid out that way (`#orchestrators` 13/13).
    pub(crate) fn sessions_base(&self) -> Option<&std::path::Path> {
        let sessions_dir = self.session_dir.parent()?;
        if sessions_dir.file_name()? != "sessions" {
            return None;
        }
        sessions_dir.parent()
    }
}

/// The coordinate an in-jail agent relays family B at, read from the crate that serves it so this
/// bridge and `tddy-sandbox-runner`'s allowlist cannot disagree about the name.
const SESSION_AGENT_SERVICE: &str = tddy_session_agents::SERVICE_NAME;

/// The coordinate a jailed `tddy-tools session-hook` reports its hooks at (`#agent-tools 7/12`),
/// read from `tddy-service-interface` so the hook, the runner's relay and this bridge agree on the name.
const ACTIVITY_SERVICE: &str = tddy_service_interface::session_activity::ACTIVITY_SERVICE;

/// Refuses a relayed hook report that names a session other than the one the jail was built for: a
/// jail reports its own hooks, and no other session's.
fn refuse_other_session(
    bound: &BoundJailSession,
    session_id: &str,
) -> Result<(), tddy_rpc::Status> {
    if session_id == bound.session_id {
        return Ok(());
    }
    Err(tddy_rpc::Status::permission_denied(format!(
        "a jail reports hooks for its own session {}, not {session_id}",
        bound.session_id
    )))
}

#[async_trait::async_trait]
impl tddy_sandbox_runner_api::api::HostRpcHandler for DaemonRpcHandler {
    async fn handle_rpc(&self, service: &str, method: &str, payload: &[u8]) -> tddy_rpc::RpcResult {
        use prost::Message;
        use tddy_rpc::Request;
        // The bridge holds the daemon weakly (a strong reference would be a cycle through the
        // host's own `sandbox_rpc_bridge` field), so the host is resolved once per call. A host
        // that is gone is a refusal, never a silent empty answer — and the variant it is wrapped
        // in does not matter: the relay turns `Unary(Err)` and `ServerStream(Err)` into the same
        // terminal `RpcStreamFrame` with `error` set (`host_relay.rs`).
        let conn = match self.host() {
            Ok(conn) => conn,
            Err(status) => return tddy_rpc::RpcResult::Unary(Err(status)),
        };
        // Only the RPCs the runner forwards ride this bridge; anything else is a wiring bug
        // (the runner's `ToolExecService` would not forward it) and is refused with `not_found`
        // rather than reaching arbitrary `SessionAgentService` surface from inside a jail.
        match (service, method) {
            (SESSION_AGENT_SERVICE, "StreamSessionAgents") => {
                let req = match StreamSessionAgentsRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode StreamSessionAgentsRequest: {e}"
                            )),
                        ));
                    }
                };
                match conn
                    .session_agents_service()
                    .stream_session_agents(Request::direct(req))
                    .await
                {
                    Ok(resp) => {
                        let mut stream = resp.into_inner();
                        let (tx, rx) = tokio::sync::mpsc::channel(16);
                        tokio::spawn(async move {
                            while let Some(frame) = stream.next().await {
                                let encoded = frame.map(|roster| roster.encode_to_vec());
                                if tx.send(encoded).await.is_err() {
                                    return;
                                }
                            }
                            // The daemon's stream ended cleanly; the receiver observes
                            // end-of-stream when this sender drops.
                        });
                        tddy_rpc::RpcResult::ServerStream(Ok(rx))
                    }
                    Err(status) => tddy_rpc::RpcResult::ServerStream(Err(status)),
                }
            }
            (SESSION_AGENT_SERVICE, "OpenAgentConversation") => {
                let req = match OpenAgentConversationRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode OpenAgentConversationRequest: {e}"
                            )),
                        ));
                    }
                };
                match conn
                    .session_agents_service()
                    .open_agent_conversation(Request::direct(req))
                    .await
                {
                    Ok(resp) => tddy_rpc::RpcResult::Unary(Ok(resp.into_inner().encode_to_vec())),
                    Err(status) => tddy_rpc::RpcResult::Unary(Err(status)),
                }
            }
            (SESSION_AGENT_SERVICE, "PromptAgentConversation") => {
                let req = match PromptAgentConversationRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode PromptAgentConversationRequest: {e}"
                            )),
                        ));
                    }
                };
                match conn
                    .session_agents_service()
                    .prompt_agent_conversation(Request::direct(req))
                    .await
                {
                    Ok(resp) => {
                        let mut stream = resp.into_inner();
                        let (tx, rx) = tokio::sync::mpsc::channel(16);
                        tokio::spawn(async move {
                            while let Some(frame) = stream.next().await {
                                let encoded = frame.map(|chunk| chunk.encode_to_vec());
                                if tx.send(encoded).await.is_err() {
                                    return;
                                }
                            }
                        });
                        tddy_rpc::RpcResult::ServerStream(Ok(rx))
                    }
                    Err(status) => tddy_rpc::RpcResult::ServerStream(Err(status)),
                }
            }
            (SESSION_AGENT_SERVICE, "ResumeAgentConversation") => {
                let req = match ResumeAgentConversationRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode ResumeAgentConversationRequest: {e}"
                            )),
                        ));
                    }
                };
                match conn
                    .session_agents_service()
                    .resume_agent_conversation(Request::direct(req))
                    .await
                {
                    Ok(resp) => {
                        let mut stream = resp.into_inner();
                        let (tx, rx) = tokio::sync::mpsc::channel(16);
                        tokio::spawn(async move {
                            while let Some(frame) = stream.next().await {
                                let encoded = frame.map(|chunk| chunk.encode_to_vec());
                                if tx.send(encoded).await.is_err() {
                                    return;
                                }
                            }
                        });
                        tddy_rpc::RpcResult::ServerStream(Ok(rx))
                    }
                    Err(status) => tddy_rpc::RpcResult::ServerStream(Err(status)),
                }
            }
            (SESSION_AGENT_SERVICE, "CancelAgentConversation") => {
                let req = match CancelAgentConversationRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode CancelAgentConversationRequest: {e}"
                            )),
                        ));
                    }
                };
                match conn
                    .session_agents_service()
                    .cancel_agent_conversation(Request::direct(req))
                    .await
                {
                    Ok(resp) => tddy_rpc::RpcResult::Unary(Ok(resp.into_inner().encode_to_vec())),
                    Err(status) => tddy_rpc::RpcResult::Unary(Err(status)),
                }
            }
            (SESSION_AGENT_SERVICE, "ReportAgentConversationState") => {
                let req = match ReportAgentConversationStateRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode ReportAgentConversationStateRequest: {e}"
                            )),
                        ));
                    }
                };
                match conn
                    .session_agents_service()
                    .report_agent_conversation_state(Request::direct(req))
                    .await
                {
                    Ok(resp) => tddy_rpc::RpcResult::Unary(Ok(resp.into_inner().encode_to_vec())),
                    Err(status) => tddy_rpc::RpcResult::Unary(Err(status)),
                }
            }
            (ACTIVITY_SERVICE, "ReportSessionStatus") => {
                let req = match ReportSessionStatusRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode ReportSessionStatusRequest: {e}"
                            )),
                        ));
                    }
                };
                if let Err(status) = refuse_other_session(&self.bound, &req.session_id) {
                    return tddy_rpc::RpcResult::Unary(Err(status));
                }
                match conn
                    .activity_service()
                    .report_session_status(Request::direct(req))
                    .await
                {
                    Ok(resp) => tddy_rpc::RpcResult::Unary(Ok(resp.into_inner().encode_to_vec())),
                    Err(status) => tddy_rpc::RpcResult::Unary(Err(status)),
                }
            }
            (ACTIVITY_SERVICE, "ReportAgentActivity") => {
                let req = match ReportAgentActivityRequest::decode(payload) {
                    Ok(r) => r,
                    Err(e) => {
                        return tddy_rpc::RpcResult::Unary(Err(
                            tddy_rpc::Status::invalid_argument(format!(
                                "decode ReportAgentActivityRequest: {e}"
                            )),
                        ));
                    }
                };
                if let Err(status) = refuse_other_session(&self.bound, &req.session_id) {
                    return tddy_rpc::RpcResult::Unary(Err(status));
                }
                match conn
                    .activity_service()
                    .report_agent_activity(Request::direct(req))
                    .await
                {
                    Ok(resp) => tddy_rpc::RpcResult::Unary(Ok(resp.into_inner().encode_to_vec())),
                    Err(status) => tddy_rpc::RpcResult::Unary(Err(status)),
                }
            }
            (EXEC_TOOL_SERVICE, "ConversationWorktree") => tddy_rpc::RpcResult::Unary(
                conn.conversation_worktree_from_jail(&self.bound, payload)
                    .await,
            ),
            (EXEC_TOOL_SERVICE, "ListExecTools") => tddy_rpc::RpcResult::Unary(
                super::svc_list_exec_tools_wiring::list_exec_tools_from_jail(
                    &conn.fs,
                    &self.bound,
                    payload,
                    &super::svc_list_exec_tools_wiring::start_choices(
                        &conn.peer_routing(),
                        conn.coding_agents().agents(),
                    ),
                    conn.installs.session_tools.as_ref(),
                ),
            ),
            _ => tddy_rpc::RpcResult::Unary(Err(tddy_rpc::Status::not_found(format!(
                "DaemonRpcHandler does not serve {service}/{method}"
            )))),
        }
    }
}

/// The host-side RPC dispatch for a sandboxed session's `SessionChannel`: routes the roster and
/// conversation RPCs the in-jail `tddy-tools` issues (forwarded by the runner as `RpcRequest`s)
/// to this daemon's `DaemonSessionHost`. The runner's `ToolExecService` forwards
/// `StreamSessionAgents` / `OpenAgentConversation` / `PromptAgentConversation` /
/// `CancelAgentConversation` / `ReportAgentConversationState`; this handler decodes each, calls the
/// matching typed method on the
/// `Arc<DaemonSessionHost>` it holds, and returns the encoded response — unary for the two
/// unary RPCs, a server stream of encoded frames for the two streaming ones. `tonic::Status`
/// errors are carried back to the in-jail caller as a single terminal `RpcStreamFrame` with
/// `error` set, which the runner's relay turns into the `tddy_rpc::Status` the caller sees.
///
/// The reference back to the host is **weak**. `sandbox_rpc_bridge` is a field *of*
/// `DaemonSessionHost`, so a strong `Arc` here would close a cycle the host could never escape:
/// the daemon would never drop, its `WorkspaceSandboxRegistry` would never drop, and every jail
/// it holds would outlive it as an orphaned `tddy-sandbox-runner` on the host. The host owns the
/// bridge; the bridge only borrows the host.
///
/// Each jail gets its own handler, **bound to the session the jail was built for**: a
/// `ConversationWorktree` request naming any other session is refused, and the session's worktree
/// is read from the session directory the daemon itself resolved for that jail — never from an id
/// the request carries.
pub(super) struct DaemonRpcHandler {
    pub(super) conn: std::sync::Weak<DaemonSessionHost>,
    pub(super) bound: daemon_rpc_handler::BoundJailSession,
}

impl DaemonRpcHandler {
    /// The daemon this bridge serves, or the refusal to answer with when it is gone.
    ///
    /// An upgrade that fails is not a transient condition to retry or to paper over: the daemon
    /// that owned the jail has been dropped, so there is no host left to serve the call and no
    /// safe place to serve it from instead. The caller is told so explicitly rather than handed a
    /// silent empty answer it would read as "no agents".
    fn host(&self) -> Result<Arc<DaemonSessionHost>, tddy_rpc::Status> {
        self.conn.upgrade().ok_or_else(|| {
            tddy_rpc::Status::unavailable(
                "the daemon that owns this sandboxed session has been shut down; its host RPC \
                 bridge cannot serve calls from inside the jail any more",
            )
        })
    }
}
