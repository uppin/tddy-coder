use serde::{Deserialize, Serialize};

/// `coding_agent.variants.<name>`: what a variant adds to the agent's ordinary launch.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct AgentVariant {
    /// Fixed flags, appended after the run template's own and before the slot flags.
    #[serde(default)]
    pub args: Vec<String>,
    /// The agent's own tools the variant withdraws, each passed through the `tool_deny` slot.
    #[serde(default)]
    pub withdraw_native: Vec<String>,
    /// The flag that loads the hooks file the daemon writes for this launch, for a variant whose
    /// own `args` keep the agent from finding that file by itself (Claude's `--setting-sources
    /// user` skips `.claude/settings.local.json`). `None`: the variant loads hooks as usual.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub hooks_flag: Option<String>,
}
