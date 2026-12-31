use std::collections::BTreeMap;

use serde::{Deserialize, Serialize};
use tddy_actions_tools::{ArgvItem, RunSection, Transport};

use super::{CodingAgentSpec, McpSlot, ToolSlot};

/// `coding_agent.acp`: one ACP launch of the agent (`#agent-tools 11/12`).
///
/// The command is rendered with `tddy_actions_tools::render_argv` over [`Self::run_section`] —
/// `{binary}` bound to the resolved binary, `route_args` to the provider route's arguments. The
/// tool server reaches the agent through the MCP slot (`acp-session`: `session/new`
/// `mcp_servers`), and a managed launch withdraws [`Self::withdraw_native`] through the deny slot.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AcpSection {
    /// The argv template of the ACP agent process.
    pub command: Vec<ArgvItem>,
    /// Set on the process on top of what the launcher passes. Values are literal.
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    /// The hooks adapter (`the ACP hooks registry port`) the driver runs with —
    /// `codex-acp-login`; `None` runs it with no hooks. A name the registry does not hold is
    /// refused at load.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooks_adapter: Option<String>,
    /// The protocol events that carry usage (`#usage-binding 3/5`): the driver appends each event
    /// satisfying every predicate, verbatim, to `<session_dir>/usage/<conversation_id>.jsonl`, where
    /// the agent's `usage:` binding reads it. Empty taps nothing.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub usage_events: Vec<tddy_usage_api::api::FieldEq>,
    /// Where an ACP launch registers its MCP server, when that differs from `coding_agent.mcp`
    /// (OpenCode: none on its PTY launch, `session/new` here). `None` uses `coding_agent.mcp`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub mcp: Option<McpSlot>,
    /// How an ACP launch withdraws native tools, when that differs from `coding_agent.tool_deny`
    /// (OpenCode: `config_env` here, `unsupported` on its PTY launch). `None` uses
    /// `coding_agent.tool_deny`.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub tool_deny: Option<ToolSlot>,
    /// The agent's own file-system and shell tools, by the names its deny slot takes — what a
    /// managed launch withdraws. Empty for an agent that cannot withdraw any.
    #[serde(default)]
    pub withdraw_native: Vec<String>,
}

impl AcpSection {
    /// This section's command as an `acp` run section, for `render_argv`.
    pub fn run_section(&self) -> RunSection {
        RunSection {
            transport: Transport::Acp,
            argv: self.command.clone(),
            env: self.env.clone(),
        }
    }
}

impl CodingAgentSpec {
    /// The agent's ACP declaration, if it has one.
    pub fn acp(&self) -> Option<&AcpSection> {
        self.agent.acp.as_ref()
    }

    /// The MCP slot an ACP launch registers its tool server through: `acp.mcp`, else
    /// `coding_agent.mcp`. `None` for an agent with no ACP mode.
    pub fn acp_mcp(&self) -> Option<&McpSlot> {
        let acp = self.acp()?;
        Some(acp.mcp.as_ref().unwrap_or(&self.agent.mcp))
    }

    /// The deny slot an ACP launch withdraws native tools through: `acp.tool_deny`, else
    /// `coding_agent.tool_deny`. `None` for an agent with no ACP mode.
    pub fn acp_tool_deny(&self) -> Option<&ToolSlot> {
        let acp = self.acp()?;
        Some(acp.tool_deny.as_ref().unwrap_or(&self.agent.tool_deny))
    }
}
