//! The definitions of the exec tools an agent's tool server is given beside the static catalog.

use tddy_tool_engine_contract::ToolDef;

/// The definitions of the exec tools an agent's tool server registers beside the static catalog
/// ([`tool_catalog`](super::catalog::tool_catalog)). Registered so that a call dispatches; offered to a
/// session only when the daemon admits them for it.
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct AgentToolDefs {
    /// The work-queue tools: plan, read and git. `list-tools` lists them and `call-tool` forwards them.
    pub work_queue: Vec<ToolDef>,
    /// The tools of a work group's own session. `call-tool` forwards them.
    pub work_group_session: Vec<ToolDef>,
    /// Every other one: project home, messages, files, base freshness, path access and language servers.
    pub session: Vec<ToolDef>,
}
