//! The interface of `tddy-session-tool-client`: protocol constants, transport/envelope value
//! types, and client bounds. Holds no I/O, no transport implementation, and no deep-module edges.

mod facilitating_daemon;
pub use facilitating_daemon::FacilitatingDaemon;
mod session_tool_client;
pub use session_tool_client::{ConversationWorktrees, SessionToolClient};

use std::path::PathBuf;
use std::time::Duration;

/// The reserved exec-tool name the daemon answers with a renewed agent token. It is not a tool: no
/// listing offers it, and the daemon answers it before routing (`tddy-daemon-rpc`'s
/// `ExecToolRpcHandler::execute_tool`).
pub const RENEW_AGENT_SESSION_TOKEN_TOOL: &str = "tddy.token.RenewAgentSession";

/// The environment variable naming the owner-only file where the daemon writes and periodically
/// renews this local session's agent token (`<session_dir>/agent-session-token`).
pub const SESSION_TOKEN_FILE_ENV: &str = "TDDY_REMOTE_SESSION_TOKEN_FILE";

/// Renew once less than this much life is left. A quarter of the 24 h TTL leaves room for a laptop
/// that sleeps through several checks.
pub const RENEWAL_MARGIN: Duration = Duration::from_secs(6 * 3600);

/// How often the renewal loop checks.
pub const RENEWAL_CHECK_INTERVAL: Duration = Duration::from_secs(15 * 60);

/// What one renewal check did.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RenewalOutcome {
    /// The token has more than the margin left.
    NotDue,
    /// The daemon issued a new token, which every later call now carries.
    Renewed { expires_at_unix: u64 },
    /// This process reaches no daemon that issues agent tokens: a sandbox socket (authenticated by
    /// the connection) or a room transport.
    NotRenewable,
}

/// How `tddy-tools --mcp` reaches the daemon's `ExecuteTool` handler.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionToolTransport {
    /// In-jail MCP → unix socket → sandbox-runner → SessionChannel → host daemon.
    SandboxIpc { socket_path: PathBuf },
    /// Direct connection to *this host's* daemon over its agent-facing unix socket, using the same
    /// `tddy-rpc` framing the sandbox socket uses.
    ///
    /// The transport a co-located agent needs when the daemon runs **embedded** in an application
    /// (Tddy Desktop): such a host serves no HTTP listener at all
    /// (`tddy_daemon::runtime::RuntimeHost::Embedded`), so [`SessionToolTransport::DaemonHttp`]
    /// pointed at `listen.web_port` reached the OAuth callback port and every tool call came back
    /// `relay parse error` from an empty 404 body.
    ///
    /// Unlike [`SessionToolTransport::SandboxIpc`] this carries a full envelope: the agent runs
    /// *beside* the jail rather than inside one, so the connection implies no session and the
    /// daemon has to be told which one is calling.
    DaemonUds {
        socket_path: PathBuf,
        session_id: String,
        session_token: String,
        daemon_instance_id: String,
    },
    /// Direct HTTP Connect POST to the daemon's `/rpc` — `ExecToolService/ExecuteTool` for tool
    /// calls, and, through the relay, the roster and conversation RPCs.
    DaemonHttp {
        session_id: String,
        daemon_url: String,
        session_token: String,
        daemon_instance_id: String,
    },
    /// Direct LiveKit RPC to a *remote* daemon's `ExecToolService` — a split session, where the
    /// agent runs on one host and its worktree lives on another
    /// (docs/ft/daemon/remote-managed-worktree.md).
    LiveKit {
        url: String,
        room: String,
        token: String,
        server_identity: String,
        session_id: String,
        session_token: String,
        daemon_instance_id: String,
    },
    /// Not a transport but the absence of a usable one: some of the LiveKit variables are set and
    /// the rest are not.
    ///
    /// Carried as an outcome rather than reported as "nothing configured" because the two are not
    /// the same failure. The LiveKit variables are only ever exported for a split session, whose
    /// worktree is on another host — `split_remote_tool_env` leaves `daemon_url` empty for exactly
    /// that reason — so there is no relay on this side to fall through to, and a stray one would
    /// answer from the wrong host's filesystem. Naming the missing variable is the only answer that
    /// points at the fault.
    IncompleteLiveKit { missing: Vec<&'static str> },
}

/// The identity fields carried in every `ExecuteToolRequest`.
///
/// The sandbox socket implies identity by the connection itself and leaves these empty. A remote
/// daemon has no such context: it resolves the worktree from `session_id` against its *own*
/// sessions base and authenticates `session_token`, so an empty envelope would find no worktree
/// and no user.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct SessionToolEnvelope {
    pub session_id: String,
    pub session_token: String,
    pub daemon_instance_id: String,
}

/// A worktree operation a conversation asks its daemon for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ConversationWorktreeOp {
    /// Hand everything committed since the base to the session worktree, 3-way.
    Pull,
    /// Delete the worktree, its branch and its base ref.
    Remove,
}

/// What the session's configured transport said to the question "which exec tools may this session
/// use".
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionExecToolAnswer {
    /// The daemon's answer: the exec tool names this session may be offered.
    Admitted(Vec<String>),
    /// No session-tool transport is configured, so there is no daemon to ask and no exec tool is
    /// registered to admit.
    NoTransport,
    /// The daemon was asked and did not answer usefully, or did not answer within the deadline.
    Failed(String),
}

/// The longest a tool call bound for a remote daemon may block.
///
/// Nothing on this path bounds a call: `RpcClient::call_server_stream` carries no deadline and
/// `dispatch_via_streaming_rpc` awaits its frames unbounded, so a codebase daemon that dies after
/// the request is published hangs the tool forever rather than failing it (docs/dev/TODO.md, "No
/// LiveKit RPC call has a client-side deadline"). Short blocks are what keeps that bounded in
/// practice: the agent drives long work through the background-job protocol and polls in slices, so
/// a dead peer shows up as one poll that never returns rather than as a session that simply stopped.
///
/// The budget also stays clear of the 30s idle deadline a *forwarded* stream imposes
/// (`PEER_FORWARD_STREAM_IDLE_TIMEOUT`). Nothing forwards today — `tddy-tools` joins the room and
/// calls the codebase daemon's participant directly, which routes the call locally — but a request
/// ever routed through a third daemon would need that margin, and 10s of it is the round trip.
pub const MAX_REMOTE_BLOCK_MS: u64 = 20_000;

/// How long an approval waits for its conversation's answer before it is refused on this side.
///
/// The daemon denies a parked approval after its own bound, 60 s (`ApprovalRoutes`). This is that
/// bound plus a margin for the daemon's answer to reach this side. It is a second copy of the
/// daemon's value because this crate does not depend on the daemon's approval crate.
pub const APPROVAL_CLIENT_BOUND: Duration = Duration::from_secs(70);
