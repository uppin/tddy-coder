use serde::{Deserialize, Serialize};
use tddy_actions_tools::ExtensionOwner;

/// How a session of a declared type is launched: a closed set, each implemented in the launcher.
/// Dispatch matches on this, never on the session type's spelling.
#[derive(Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, Hash, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum LaunchKind {
    /// The tool is a coding agent whose `run:` section is a PTY: started, resumed and re-attached
    /// through the spec-driven CLI launch.
    AgentCli,
    /// `tddy-coder`: its binary is the start's `tool_path`, one of the daemon's `allowed_tools`, and
    /// it is spawned as a tool session over LiveKit.
    TddyCoder,
}
/// One session type a host declares: its section, and the id of the tool file that declares it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct DeclaredSessionType {
    pub session_type: String,
    pub launch: LaunchKind,
    pub label: String,
    /// The tool file that declares it — for [`LaunchKind::AgentCli`], the coding agent it runs.
    pub tool_id: String,
}

impl LaunchKind {
    /// The word a tool file declares this launch with.
    pub fn name(self) -> &'static str {
        match self {
            Self::AgentCli => "agent_cli",
            Self::TddyCoder => "tddy_coder",
        }
    }
}
impl std::fmt::Display for LaunchKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(self.name())
    }
}
