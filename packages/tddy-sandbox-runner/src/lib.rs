//! Shared sandbox runner + host-side `SessionChannel` relay.
//!
//! The in-jail runner (gRPC `SessionChannel` server, PTY bridge, `HTTPS_PROXY` CONNECT
//! egress shim) and the host-side relay that turns CONNECT tunnels into real outbound sockets are
//! platform-agnostic. They live here so the Darwin Seatbelt backend, the Linux cgroups backend,
//! the daemon, the standalone app, and tests all reuse one implementation instead of duplicating
//! it.

pub use api::egress_policy;
pub use tddy_sandbox_runner_api::api;

mod conversation_root;
pub mod exec_plan;
pub mod host_relay;
mod host_relay_port;
pub mod jail_env;
pub mod runner;
mod stderr_redirect;
mod stdio_framing;

pub use stderr_redirect::{install_stderr_redirect, StderrRedirect};
pub use stdio_framing::{
    install_stdio_framing, stdio_framing, NoStdioFraming, StdioFramingAlreadyInstalled,
};

pub use conversation_root::CONVERSATION_WORKTREES_DIR;
pub use egress_policy::{EgressGuard, EgressRefusal};
pub use exec_plan::{run_exec_plan, ExecPlan, ExecPlanFile};
pub use host_relay::{
    relay_egress_request, run_host_relay, run_host_relay_with_in_jail_tools,
    run_host_relay_with_rpc, HostRelayConfig, HostRpcHandler, HostTerminalEvent, HostToolHandler,
    InJailToolDispatcher, NullRpcHandler, NullToolHandler, SessionChannelClient,
    StdioSandboxClient, IN_JAIL_TOOL_TIMEOUT,
};
pub use host_relay_port::RunnerHostRelay;
pub use jail_env::session_id_from_env;
pub use runner::{
    connect_sandbox_client, connect_sandbox_client_uds, connect_uds_channel, relays_to_the_host,
    resolve_secret_envs, resolve_workspace_tools_transport, run_sandbox_runner,
    run_workspace_tool_runner, SandboxRunnerArgs, WorkspaceToolsTransport,
};

/// Re-exported so host-relay callers can implement [`HostToolHandler`] without depending on
/// `tddy-service` directly.
pub use tddy_service_interface::proto::exec_tools::ExecuteToolResponse;
