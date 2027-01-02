//! What this library is handed by its program: the session tool client and the runner of the agents
//! defined in this process. Each is installed once, at startup. Without one, nothing is done in its
//! place: every request is refused, naming the call that was missed.

use std::sync::{Arc, OnceLock};

use async_trait::async_trait;
use tddy_discovery_api::api::subagent::DefinedAgents;
use tddy_session_tool_client_api::api::{
    ConversationWorktreeOp, ConversationWorktrees, FacilitatingDaemon, SessionExecToolAnswer,
    SessionToolClient, SessionToolEnvelope, SessionToolTransport,
};

static SESSION_TOOL_CLIENT: OnceLock<Arc<dyn SessionToolClient>> = OnceLock::new();
static DEFINED_AGENTS: OnceLock<Arc<dyn DefinedAgents>> = OnceLock::new();

/// What a request is told when no session tool client was installed.
const NO_CLIENT: &str =
    "no session tool client is installed: the program must call install_session_tool_client";

/// A port was already installed in this process.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct SessionPortAlreadyInstalled {
    port: &'static str,
}

impl std::fmt::Display for SessionPortAlreadyInstalled {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{} is already installed in this process", self.port)
    }
}

impl std::error::Error for SessionPortAlreadyInstalled {}

/// Hand this library the way to the session's daemon. The program calls this once at startup; the
/// first installation wins.
pub fn install_session_tool_client(
    client: Arc<dyn SessionToolClient>,
) -> Result<(), SessionPortAlreadyInstalled> {
    SESSION_TOOL_CLIENT
        .set(client)
        .map_err(|_| SessionPortAlreadyInstalled {
            port: "a session tool client",
        })
}

/// Hand this library the runner of the agents defined in this process. The program calls this once
/// at startup; the first installation wins.
pub fn install_defined_agents(
    agents: Arc<dyn DefinedAgents>,
) -> Result<(), SessionPortAlreadyInstalled> {
    DEFINED_AGENTS
        .set(agents)
        .map_err(|_| SessionPortAlreadyInstalled {
            port: "a defined-agent runner",
        })
}

/// The installed client, or the one that has no transport and refuses every request.
pub(crate) fn session_tool_client() -> Arc<dyn SessionToolClient> {
    SESSION_TOOL_CLIENT
        .get()
        .cloned()
        .unwrap_or_else(|| Arc::new(NoSessionToolClient))
}

/// The installed runner, or why there is none.
pub(crate) fn defined_agents() -> Result<Arc<dyn DefinedAgents>, String> {
    DEFINED_AGENTS.get().cloned().ok_or_else(|| {
        "no defined-agent runner is installed: the program must call install_defined_agents"
            .to_string()
    })
}

struct NoSessionToolClient;

/// The refusal, in the shape a tool answer has.
fn refused_answer() -> String {
    crate::subagent_runtime::subagent_error_json(NO_CLIENT)
}

#[async_trait]
impl FacilitatingDaemon for NoSessionToolClient {
    fn detect_transport(&self) -> Option<SessionToolTransport> {
        log::warn!(
            target: "tddy_tools::session_agents",
            "no session tool client is installed (install_session_tool_client), so no session-tool \
             transport can be detected"
        );
        None
    }

    async fn connect(
        &self,
        _transport: &SessionToolTransport,
    ) -> Result<(Arc<dyn tddy_rpc::RpcClientTransport>, SessionToolEnvelope), String> {
        Err(NO_CLIENT.to_string())
    }
}

#[async_trait]
impl ConversationWorktrees for NoSessionToolClient {
    async fn conversation_worktree(
        &self,
        _conversation_id: &str,
        _op: ConversationWorktreeOp,
    ) -> String {
        refused_answer()
    }

    async fn sync_conversation_worktree(&self, _conversation_id: &str) -> String {
        refused_answer()
    }

    async fn reset_conversation_worktree(
        &self,
        _conversation_id: &str,
        _commit: Option<&str>,
    ) -> String {
        refused_answer()
    }

    async fn diff_conversation_worktree(
        &self,
        _conversation_id: &str,
        _from: Option<&str>,
        _to: Option<&str>,
    ) -> String {
        refused_answer()
    }

    async fn pull_conversation_range(
        &self,
        _conversation_id: &str,
        _from: Option<&str>,
        _to: Option<&str>,
        _already_pulled: &[String],
    ) -> String {
        refused_answer()
    }
}

#[async_trait]
impl SessionToolClient for NoSessionToolClient {
    async fn dispatch_session_tool(&self, _tool_name: &str, _args: serde_json::Value) -> String {
        refused_answer()
    }

    async fn dispatch_conversation_tool(
        &self,
        _conversation_id: &str,
        _tool_name: &str,
        _args: serde_json::Value,
    ) -> String {
        refused_answer()
    }

    async fn session_exec_tool_answer(&self) -> SessionExecToolAnswer {
        SessionExecToolAnswer::NoTransport
    }

    async fn request_approval(
        &self,
        _conversation_id: &str,
        _tool_name: &str,
        _input: &serde_json::Value,
    ) -> Result<bool, String> {
        Err(NO_CLIENT.to_string())
    }
}
