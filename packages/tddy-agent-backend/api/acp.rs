//! The ACP conversation values and ports: what a caller that opens or drives an ACP
//! coding-agent session names without running the driver.
//!
//! The command a driver spawns, the session it opens, the permission requests it asks and the
//! turns it takes are values and ports here; the driver, its child process and its worker
//! thread stay in the implementation, which re-exports this interface at its old paths.

use std::path::PathBuf;
use std::sync::Arc;
use std::time::Duration;

use tddy_session_store_api::api::error::BackendError;

use crate::api::acp_update::{AcpToolStatus, AcpUpdate};
use crate::api::adapters::HeadlessRenderer;

/// How to start the agent child: program, arguments, extra environment, working directory.
#[derive(Debug, Clone, Default)]
pub struct AcpAgentCommand {
    pub program: PathBuf,
    pub args: Vec<String>,
    /// Added to the inherited environment (a provider route's plain and secret variables).
    pub env: Vec<(String, String)>,
    /// The child's working directory; `None` inherits the parent's.
    pub cwd: Option<PathBuf>,
}

/// A stdio MCP server the agent is asked to connect to for a session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct McpServerSpec {
    pub name: String,
    pub command: PathBuf,
    pub args: Vec<String>,
    pub env: Vec<(String, String)>,
    /// The directory an inline registration starts the server in; the agent's own working
    /// directory when `None`.
    pub cwd: Option<PathBuf>,
}

/// Where a conversation's tapped usage events go and which events count: the file, and the
/// predicates from the spec's `usage_events` an event must all satisfy.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageTapSpec {
    pub path: PathBuf,
    pub events: Vec<tddy_usage::FieldEq>,
}

/// The directory under a session's directory that holds its conversations' tapped usage files.
pub const USAGE_TAP_DIR: &str = "usage";

impl UsageTapSpec {
    /// The tap of `conversation_id` in the session at `session_dir`:
    /// `<session_dir>/usage/<conversation_id>.jsonl`, keeping the events satisfying `events`.
    /// `None` when `events` is empty — a spec declaring no usage events taps nothing.
    pub fn for_conversation(
        session_dir: &std::path::Path,
        conversation_id: &str,
        events: Vec<tddy_usage::FieldEq>,
    ) -> Option<Self> {
        (!events.is_empty()).then(|| UsageTapSpec {
            path: session_dir
                .join(USAGE_TAP_DIR)
                .join(format!("{conversation_id}.jsonl")),
            events,
        })
    }
}

/// What an ACP driver opens.
#[derive(Debug, Clone, Default)]
pub struct OpenSession {
    /// Absolute working directory of the ACP session.
    pub cwd: PathBuf,
    /// An ACP session id to resume with `session/load`; `None` opens a fresh one.
    pub resume: Option<String>,
    /// A model to apply with `session/set_model`.
    pub model: Option<String>,
    pub mcp_servers: Vec<McpServerSpec>,
    /// Sent verbatim as `_meta` on `session/new` / `session/load`.
    pub meta: Option<serde_json::Map<String, serde_json::Value>>,
    /// Where the session's usage updates are tapped; `None` taps nothing.
    pub usage_tap: Option<UsageTapSpec>,
}

/// An opened ACP session.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpSession {
    pub session_id: String,
    /// The model ids the agent advertised for the session (empty when it advertised none).
    pub available_models: Vec<String>,
    /// The model in force after opening.
    pub current_model: Option<String>,
}

/// Why a prompt turn ended, in ACP's own terms.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AcpStopReason {
    EndTurn,
    MaxTokens,
    MaxTurnRequests,
    Refusal,
    Cancelled,
}

/// The end of one prompt turn: why it ended and the agent's text for it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AcpTurnEnd {
    pub stop_reason: AcpStopReason,
    pub text: String,
}

/// Receives every [`AcpUpdate`] of a turn, in order.
pub type AcpUpdateSink = Arc<dyn Fn(AcpUpdate) + Send + Sync>;

/// One option the agent offers on a permission request.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PermissionOptionView {
    pub option_id: String,
    pub name: String,
    /// `allow_once`, `allow_always`, `reject_once` or `reject_always`.
    pub kind: String,
}

/// A `session/request_permission` from the agent.
#[derive(Debug, Clone, PartialEq)]
pub struct PermissionRequest {
    pub session_id: String,
    pub tool_call_id: String,
    pub title: Option<String>,
    pub raw_input: Option<serde_json::Value>,
    /// ACP's tool kind of the call asking, by its wire name; `None` when the agent named none.
    pub kind: Option<String>,
    pub options: Vec<PermissionOptionView>,
}

/// The answer to a [`PermissionRequest`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum PermissionDecision {
    Selected { option_id: String },
    Cancelled,
}

/// Answers the agent's permission requests. The driver asks it and sends its decision verbatim.
#[async_trait::async_trait]
pub trait PermissionHandler: Send + Sync {
    async fn decide(&self, request: PermissionRequest) -> PermissionDecision;
}

/// Picks the first `allow_once` option — what the workflow backends have always answered.
#[derive(Debug, Clone, Copy, Default)]
pub struct AllowOnce;

/// The kind ACP gives an option that allows one call.
pub const ALLOW_ONCE_KIND: &str = "allow_once";

#[async_trait::async_trait]
impl PermissionHandler for AllowOnce {
    async fn decide(&self, request: PermissionRequest) -> PermissionDecision {
        match request
            .options
            .into_iter()
            .find(|option| option.kind == ALLOW_ONCE_KIND)
        {
            Some(option) => PermissionDecision::Selected {
                option_id: option.option_id,
            },
            None => PermissionDecision::Cancelled,
        }
    }
}

/// What the driver does after a session call failed, as an agent's hooks decide.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionErrorVerdict {
    /// Fail the call with the error.
    Fail,
    /// The hook recovered (e.g. ran `codex login`); retry the call once.
    RetryOnce,
}

/// Per-agent behaviour around the shared driver.
#[async_trait::async_trait]
pub trait AcpAgentHooks: Send + Sync {
    /// Called when `session/new` or `session/load` failed with `message`.
    async fn on_session_error(&self, _message: &str) -> SessionErrorVerdict {
        SessionErrorVerdict::Fail
    }
}

/// Hooks that change nothing.
#[derive(Debug, Clone, Copy, Default)]
pub struct NoHooks;

impl AcpAgentHooks for NoHooks {}

/// How long one session open may take before it is refused.
pub const SESSION_OPEN_DEADLINE: Duration = Duration::from_secs(120);

/// How to run the CLI for every turn of one headless conversation.
#[derive(Clone, Default)]
pub struct HeadlessCommand {
    /// Added to the inherited environment (a provider route's variables), on every turn, before
    /// the spec's own `headless.env`.
    pub env: Vec<(String, String)>,
    pub cwd: Option<PathBuf>,
    pub model: Option<String>,
    /// claude only: the MCP tool its permission prompts are routed to.
    pub permission_prompt_tool: Option<String>,
    /// Native tools withdrawn from the CLI, where it can withdraw them.
    pub disallowed_tools: Vec<String>,
    /// oz only: the agent profile the run executes under (`--profile`).
    pub profile: Option<String>,
    /// The tool server handed to the CLI through the spec's MCP slot.
    pub mcp_server: Option<McpServerSpec>,
    /// Where each turn's rendered registration files are written; a turn without one is refused.
    pub scratch_dir: Option<PathBuf>,
    /// The agent's declaration each turn's argv is rendered from, and the adapter its stream is
    /// read through. A turn without one is refused: no argv is built by hand.
    pub renderer: Option<Arc<dyn HeadlessRenderer>>,
    /// How long one turn may run before its process group is killed; a default when `None`.
    pub turn_deadline: Option<Duration>,
    /// Where the turn's usage events are tapped; `None` taps nothing.
    pub usage_tap: Option<UsageTapSpec>,
}

impl std::fmt::Debug for HeadlessCommand {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("HeadlessCommand")
            .field("env", &self.env)
            .field("cwd", &self.cwd)
            .field("model", &self.model)
            .field("permission_prompt_tool", &self.permission_prompt_tool)
            .field("disallowed_tools", &self.disallowed_tools)
            .field("profile", &self.profile)
            .field("mcp_server", &self.mcp_server)
            .field("scratch_dir", &self.scratch_dir)
            .field("renderer", &self.renderer.as_ref().map(|r| r.agent_id()))
            .field("turn_deadline", &self.turn_deadline)
            .field("usage_tap", &self.usage_tap)
            .finish()
    }
}

/// One conversation's turns, whichever transport takes them.
#[async_trait::async_trait]
pub trait ConversationDriver: Send + Sync {
    /// One prompt turn; every update goes to `updates` as it streams.
    async fn prompt_turn(
        &self,
        prompt: String,
        updates: Option<AcpUpdateSink>,
    ) -> Result<AcpTurnEnd, BackendError>;

    /// Cancel the running turn; it then ends as cancelled.
    async fn cancel_turn(&self) -> Result<(), BackendError>;

    /// The agent process's id, while it runs. `None` for a headless conversation, whose CLI
    /// process exists only for the length of a turn.
    fn agent_pid(&self) -> Option<u32> {
        None
    }
}

pub use crate::api::acp_update::{AcpToolStatus, AcpUpdate};
