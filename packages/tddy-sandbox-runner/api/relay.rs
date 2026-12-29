//! What a host injects into its side of a `SessionChannel`, and how the relay is configured.

use std::sync::Arc;
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;
use tokio::sync::mpsc;

use crate::api::EgressGuard;

/// Injected tool-execution behavior for the host side of a sandbox `SessionChannel`.
#[async_trait]
pub trait HostToolHandler: Send + Sync + 'static {
    /// Execute a tool requested by the in-jail agent and return its response.
    ///
    /// `conversation_id` names the subagent conversation the call belongs to, empty for the
    /// agent's own calls; a non-empty one runs the call in that conversation's worktree.
    async fn execute(
        &self,
        session_id: &str,
        conversation_id: &str,
        tool_name: &str,
        args_json: &str,
    ) -> ExecuteToolResponse;
}

/// Injected RPC-dispatch behavior for the host side of a sandbox `SessionChannel`.
///
/// The in-jail `tddy-tools` reaches its facilitating daemon's `ConnectionService` over the
/// `SessionChannel` for the roster and conversation RPCs a managed session needs. The runner
/// forwards each as an [`RpcRequest`]; the host dispatches it here and the response (unary or
/// server-streaming) rides back as [`RpcStreamFrame`]s multiplexed by `request_id`. The host is
/// the only thing the jail can reach, and these RPCs live on the daemon — so the daemon supplies
/// the implementation that calls its `DaemonSessionHost`; the standalone app and tests supply
/// [`NullRpcHandler`], which refuses every call the way a daemon-less session should.
///
/// [`RpcRequest`]: tddy_service_interface::proto::sandbox::RpcRequest
/// [`RpcStreamFrame`]: tddy_service_interface::proto::sandbox::RpcStreamFrame
#[async_trait]
pub trait HostRpcHandler: Send + Sync + 'static {
    /// Dispatch `service`/`method` with the encoded request `payload`, returning either a single
    /// encoded response body or a server stream of them. A `Unary` error or a `ServerStream` error
    /// is carried back to the in-jail caller as a single terminal `RpcStreamFrame` with `error` set.
    async fn handle_rpc(&self, service: &str, method: &str, payload: &[u8]) -> tddy_rpc::RpcResult;
}

/// An RPC handler that refuses every call with `UNIMPLEMENTED`. The correct handler for a session
/// with no daemon in the loop (the standalone app) and for tests that do not exercise the roster
/// or conversation RPCs.
///
/// Nothing routine reaches it: `tddy-sandbox-app` declares its roster fixed for the session's
/// lifetime (`TDDY_SUBAGENT_ROSTER_STATIC`, the static roster the in-jail roster stream honours),
/// so the in-jail
/// `tddy-tools` answers `subagent_*` from its spawn seed and opens no roster subscription. A call
/// that does arrive is a caller assuming a daemon that is not there, and the refusal names it
/// rather than hanging.
#[derive(Default, Clone)]
pub struct NullRpcHandler;

#[async_trait]
impl HostRpcHandler for NullRpcHandler {
    async fn handle_rpc(
        &self,
        service: &str,
        method: &str,
        _payload: &[u8],
    ) -> tddy_rpc::RpcResult {
        tddy_rpc::RpcResult::Unary(Err(tddy_rpc::Status::unimplemented(format!(
            "this host does not serve {service}/{method}"
        ))))
    }
}

/// Wiring for one run of the host relay ([`crate::api::HostRelay::run_host_relay_with_rpc`]).
pub struct HostRelayConfig {
    /// Session id used on outbound frames (e.g. `SubscribeTerminal`).
    pub session_id: String,
    /// PTY output bytes from the jail are forwarded here (the daemon fans into broadcast+capture;
    /// tests collect them into a buffer).
    pub terminal_sink: mpsc::UnboundedSender<Bytes>,
    /// When set, the jail's terminal is reported here **instead of** `terminal_sink`: its output
    /// and every size change the jail applied, on one channel and in the order they happened. A
    /// consumer that keeps a screen model needs both in order — a size change read before or after
    /// the output it sat between would reinterpret that output at the wrong grid.
    pub terminal_events: Option<mpsc::UnboundedSender<HostTerminalEvent>>,
    /// Initial terminal dimensions sent with `SubscribeTerminal`.
    pub initial_cols: u32,
    pub initial_rows: u32,
    /// The jail's egress policy, checked on every `TunnelOpen` independently of the in-jail shim —
    /// a jailed process that speaks the relay protocol directly is refused here (`#agent-tools 3/12`).
    pub egress: EgressGuard,
}

/// What the jail's terminal reported, in the order it reported it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum HostTerminalEvent {
    /// Bytes the jail's PTY produced.
    Output(Bytes),
    /// The jail's PTY was opened at, or resized to, this grid.
    Resized { cols: u16, rows: u16 },
}

impl HostRelayConfig {
    /// Config with the default 80x24 terminal size (suitable for headless callers and tests).
    pub fn new(session_id: impl Into<String>, terminal_sink: mpsc::UnboundedSender<Bytes>) -> Self {
        let session_id = session_id.into();
        Self {
            session_id: session_id.clone(),
            terminal_sink,
            terminal_events: None,
            initial_cols: 80,
            initial_rows: 24,
            egress: EgressGuard::unrestricted(session_id),
        }
    }

    /// Enforce `egress` on the jail's `TunnelOpen`s rather than admitting every host.
    pub fn with_egress(mut self, egress: EgressGuard) -> Self {
        self.egress = egress;
        self
    }

    /// Report the jail's terminal output and size changes, in order, on `events` rather than its
    /// bytes alone on `terminal_sink`.
    pub fn with_terminal_events(
        mut self,
        events: mpsc::UnboundedSender<HostTerminalEvent>,
    ) -> Self {
        self.terminal_events = Some(events);
        self
    }
}

/// How long one in-jail tool call may wait for its answer before its channel is declared lost.
///
/// Comfortably above the tool engine's own ceilings (a blocking `Shell` defaults to 30s and takes
/// its limit from the caller), because a call that outlives this leaves the host unable to tell
/// which answer belongs to which request — the frame carries no request id, so the channel is torn
/// down rather than reused.
///
/// Public, and the daemon's own in-jail exchange (`tddy_daemon_sandbox::workspace_tool_sandbox`) uses this
/// very constant rather than a matching number of its own. Two hosts drive this protocol into the
/// same jail, and a call still legitimate on one of them must not already be abandoned on the
/// other — an invariant a second declaration states but nothing enforces.
pub const IN_JAIL_TOOL_TIMEOUT: Duration = Duration::from_secs(600);

/// Tool handler for a session that answers none: every `tool_request` the jail sends **out** to
/// the host is refused.
///
/// The outward direction, and only that one — the inward `in_jail_tool_request` the runner also
/// carries is its `InJailToolDispatcher`'s, and a session can serve one, the other, or neither. Two
/// kinds of session wire this: a generic confined pty action, which runs a command and hosts no
/// agent to make tool calls; and a `sandboxed` codebase session, where the tools run *inside* the
/// jail and a request coming the other way is one nothing in the session could have made.
pub struct NullToolHandler;

#[async_trait]
impl HostToolHandler for NullToolHandler {
    async fn execute(
        &self,
        _session_id: &str,
        _conversation_id: &str,
        tool_name: &str,
        _args_json: &str,
    ) -> ExecuteToolResponse {
        ExecuteToolResponse {
            is_error: true,
            error_message: format!(
                "this session serves no host-side tools, so {tool_name} cannot be run here"
            ),
            ..Default::default()
        }
    }
}

#[async_trait]
impl<T: HostToolHandler + ?Sized> HostToolHandler for Arc<T> {
    async fn execute(
        &self,
        session_id: &str,
        conversation_id: &str,
        tool_name: &str,
        args_json: &str,
    ) -> ExecuteToolResponse {
        (**self)
            .execute(session_id, conversation_id, tool_name, args_json)
            .await
    }
}
