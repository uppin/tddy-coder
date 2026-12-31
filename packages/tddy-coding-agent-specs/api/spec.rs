//! The validated view of one agent: the tool's id, its run section and its `coding_agent` section.

use std::collections::{BTreeMap, BTreeSet};

use serde::{Deserialize, Serialize};
use tddy_actions_tools::RunSection;
use tddy_agent_backend_api::api::provider_route::RouteSupport;

use super::conversation::ConversationSlot;
use super::{
    AcpSection, ActivitySlot, AgentVariant, Capability, EffortSlot, HeadlessSection, HooksSlot,
    InstructionsSlot, McpSlot, ModelReportSource, ModelsSection, Placement, ResumeSlot, RouteSlot,
    ToolSlot, TurnInputSlot,
};

/// One coding agent: the tool's id, its run section, and its `coding_agent` section.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodingAgentSpec {
    pub id: String,
    pub run: RunSection,
    pub agent: CodingAgentSection,
}

/// The `coding_agent` section of an agent's tool file.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct CodingAgentSection {
    /// Where the tool server registration goes, and in what shape.
    pub mcp: McpSlot,
    /// The flag each pre-approved tool is passed with — or `unsupported`.
    pub tool_allow: ToolSlot,
    /// The flag each withdrawn tool is passed with — or `unsupported`.
    pub tool_deny: ToolSlot,
    /// The flag naming the MCP tool the agent asks before running anything not pre-approved — or
    /// `unsupported`.
    pub permission_prompt: ToolSlot,
    pub instructions: InstructionsSlot,
    pub hooks: HooksSlot,
    pub models: ModelsSection,
    /// What context sync copies from a codebase into the agent's working directory.
    #[serde(default)]
    pub context_globs: Vec<String>,
    /// How the agent runs headless — one invocation per turn, its output read by a named adapter
    /// (`#agent-tools 6/12`). `None` for an agent with no headless mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub headless: Option<HeadlessSection>,
    /// What a provider route needs of this agent (`#agent-tools 8/12`): whether a jailed launch
    /// requires one, and how the route's file and key reach the agent. `None` for an agent whose
    /// route is environment only and optional in a jail.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub route: Option<RouteSlot>,
    /// How a resume finds the agent's own conversation (`#agent-tools 8/12`): the adapter that reads
    /// the token off the exited session's terminal. `None` for an agent resumed by an id the
    /// daemon owns (Claude's session id, Cursor's chat id) or by its worktree (`--continue`).
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub resume: Option<ResumeSlot>,
    /// Where the agent may run (`#agent-tools 8/12`). Absent means both; `[host]` refuses a
    /// sandboxed start up front, naming the placements ([`CodingAgentSpec::require_placement`]).
    #[serde(default = "Placement::anywhere")]
    pub placements: Vec<Placement>,
    /// Named ways of running this same agent with fixed extra flags and native tools withdrawn
    /// (`#agent-tools 10/12`) — `host_agent`, the agent a split session runs on this host against a
    /// codebase that lives elsewhere. Empty for an agent with none.
    #[serde(default, skip_serializing_if = "BTreeMap::is_empty")]
    pub variants: BTreeMap<String, AgentVariant>,
    /// How the agent runs over the Agent Client Protocol (`#agent-tools 11/12`): its launch
    /// command, the hooks adapter its driver runs with, and how a managed launch withdraws its
    /// native tools. `None` for an agent with no ACP mode.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub acp: Option<AcpSection>,
    /// What a session of the agent offers (`#agent-tools 12/12`): every gate that used to compare
    /// a session type with `"claude-cli"` reads this instead ([`CodingAgentSpec::has`]). A word that
    /// is not a [`Capability`] is refused at load. Empty for an agent that offers none.
    #[serde(default, skip_serializing_if = "BTreeSet::is_empty")]
    pub capabilities: BTreeSet<Capability>,
    /// How long an orchestrated session's permission hook waits for its orchestrator's answer
    /// before the agent shows its own prompt, in seconds (`#agent-tools 12/12`; was daemon.yaml
    /// `claude_cli.answer_wait_secs`). [`DEFAULT_ANSWER_WAIT_SECS`] when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub answer_wait_secs: Option<u64>,
    /// The operator-facing name a route refusal leads with (`#agent-tools 13/19`): `Claude Code`,
    /// `Muse Code`. Read through [`CodingAgentSpec::product`], which answers the id when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub product: Option<String>,
    /// How the session's own conversation is identified across its start and resumes
    /// (`#agent-tools 14/19`): the daemon's session id, a minted id, the worktree, or a resume
    /// token. Read through [`CodingAgentSpec::conversation`], which derives it when absent.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub conversation: Option<ConversationSlot>,
    /// The permission modes the agent's launch takes, in picker order — the values its argv's
    /// `{permission_mode}` binding may be given. Empty for an agent whose launch binds no
    /// permission mode. A picker offers these rather than naming an agent's modes in its own
    /// code (the sweep: agent metadata lives only in YAML).
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub permission_modes: Vec<String>,
    /// Where this agent's token usage lives and how to read it (`#usage-binding`): the sources a
    /// session's usage snapshot is evaluated from by the agent-agnostic `tddy-usage` engine. `None`
    /// for an agent that declares none — its sessions report only their tddy subagents.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage: Option<tddy_usage_api::api::UsageSection>,
    /// The daemon's variables this agent's process is also started with, on top of the base set
    /// (`tddy_coding_agent_specs::AgentEnvBase`) — its provider keys and the agent-specific
    /// variables it reads (`#agent-tools 28/28`). Each entry is a name or a `PREFIX_*` pattern; one
    /// matching `TDDY_*` is refused at load. Empty for an agent that reads none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub pass_env: Vec<String>,
    /// The reasoning effort levels a session of this agent can be started at, and how its launch
    /// carries the chosen one (`#orchestrators` 3/11). `None` for an agent that takes no effort:
    /// a start naming one is refused. Read through [`CodingAgentSpec::effort`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub effort: Option<EffortSlot>,
    /// How a new turn reaches a running session of this agent (`#orchestrators` 4/11): a terminal
    /// paste and a submit key, or an ACP prompt. `None` for an agent that takes no message: a
    /// `SendSessionMessage` to its session is refused naming it. Read through
    /// [`CodingAgentSpec::turn_input`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub turn_input: Option<TurnInputSlot>,
    /// Where a running session of this agent reports the model it is on now, so its record (and
    /// so its resume) follows a model picked inside the agent. Empty for an agent that reports
    /// none. Read through [`CodingAgentSpec::model_report`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub model_report: Vec<ModelReportSource>,
    /// The directories under the agent's home that hold its settings and chat files
    /// (`#orchestra` 1/9), each relative to that home: an orchestrator's read reach includes them
    /// under the OS user's home and under the agent's persistent tddy home. Read through
    /// [`CodingAgentSpec::home_dirs`].
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub home_dirs: Vec<String>,
    /// How a session of this agent is given the name other sessions of it on the same host address
    /// it by natively (`#orchestra` 2/9): the flag the name is passed with. `None` for an agent
    /// with no native peer messaging. Read through [`CodingAgentSpec::peer_name`].
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub peer_name: Option<PeerNameSlot>,
    /// Where a session's activity — what was said, and the tool calls — is read from: the agent's
    /// hooks, its own transcript file, or both, and how that file's lines map to activity. Hooks
    /// alone, naming no spoken message, when absent. Read through [`CodingAgentSpec::activity`].
    #[serde(default, skip_serializing_if = "ActivitySlot::is_default")]
    pub activity: ActivitySlot,
}

/// The `peer_name` slot: `peer_name: { flag: --name }`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PeerNameSlot {
    /// The flag the session's peer name follows on the agent's command line.
    pub flag: String,
}

/// How long an orchestrated session's permission hook waits for its orchestrator's answer when the
/// agent's spec sets no `coding_agent.answer_wait_secs`.
pub const DEFAULT_ANSWER_WAIT_SECS: u64 = 120;

impl CodingAgentSpec {
    /// `coding_agent.answer_wait_secs`, or [`DEFAULT_ANSWER_WAIT_SECS`].
    pub fn answer_wait_secs(&self) -> u64 {
        self.agent
            .answer_wait_secs
            .unwrap_or(DEFAULT_ANSWER_WAIT_SECS)
    }

    /// The capabilities the agent declares.
    pub fn capabilities(&self) -> &BTreeSet<Capability> {
        &self.agent.capabilities
    }

    /// Whether the agent declares `capability` — the question every agent gate asks.
    pub fn has(&self, capability: Capability) -> bool {
        self.agent.capabilities.contains(&capability)
    }

    /// What a provider route can do with the agent: `coding_agent.route.providers` and `.shape`, or
    /// no providers when the spec has no `route` section — an agent that cannot be routed.
    pub fn route_support(&self) -> RouteSupport {
        match &self.agent.route {
            Some(route) => RouteSupport {
                providers: route.providers.clone(),
                shape: route.shape,
            },
            None => RouteSupport::default(),
        }
    }

    /// `coding_agent.conversation`; when the spec declares none, [`ConversationSlot::ResumeToken`]
    /// for a spec with a `resume` slot and [`ConversationSlot::Worktree`] otherwise — what the
    /// generic launch resumed by before the slot existed.
    pub fn conversation(&self) -> ConversationSlot {
        match (&self.agent.conversation, &self.agent.resume) {
            (Some(declared), _) => declared.clone(),
            (None, Some(_)) => ConversationSlot::ResumeToken,
            (None, None) => ConversationSlot::Worktree,
        }
    }

    /// `coding_agent.effort`: the levels the agent takes and how its launch carries one; `None`
    /// for an agent that takes no effort.
    pub fn effort(&self) -> Option<&EffortSlot> {
        self.agent.effort.as_ref()
    }

    /// `coding_agent.home_dirs`: the directories under the agent's home holding its settings and
    /// chat files, relative to that home; empty when the agent declares none.
    pub fn home_dirs(&self) -> &[String] {
        &self.agent.home_dirs
    }

    /// `coding_agent.peer_name`: how a session is given the name its peers on the host address it by
    /// natively; `None` for an agent with no native peer messaging.
    pub fn peer_name(&self) -> Option<&PeerNameSlot> {
        self.agent.peer_name.as_ref()
    }

    /// `coding_agent.turn_input`: how a new turn reaches a running session of the agent; `None`
    /// for an agent that takes no message.
    pub fn turn_input(&self) -> Option<&TurnInputSlot> {
        self.agent.turn_input.as_ref()
    }

    /// `coding_agent.model_report`: where a running session reports its current model, tried in
    /// order; empty for an agent that reports none.
    pub fn model_report(&self) -> &[ModelReportSource] {
        &self.agent.model_report
    }

    /// `coding_agent.activity`: where a session's prompts, replies and tool calls are read from.
    pub fn activity(&self) -> &ActivitySlot {
        &self.agent.activity
    }

    /// `coding_agent.product`, or the agent id when the spec declares none.
    pub fn product(&self) -> &str {
        self.agent.product.as_deref().unwrap_or(&self.id)
    }

    /// `coding_agent.pass_env`: the names and `PREFIX_*` patterns of the daemon variables the
    /// agent's process is also started with.
    pub fn pass_env(&self) -> &[String] {
        &self.agent.pass_env
    }
}

#[cfg(test)]
mod tool_slot_tests {
    use pretty_assertions::assert_eq;

    use crate::api::{FlagSlot, ToolSlot, Unsupported};

    #[test]
    fn a_tool_slot_reads_a_flag_map() {
        // When
        let slot: ToolSlot = serde_yaml::from_str("{ flag: --disallowedTools }").unwrap();

        // Then
        assert_eq!(
            slot,
            ToolSlot::Flag(FlagSlot {
                flag: "--disallowedTools".to_string(),
            })
        );
    }

    #[test]
    fn a_tool_slot_reads_the_word_unsupported() {
        // When
        let slot: ToolSlot = serde_yaml::from_str("unsupported").unwrap();

        // Then
        assert_eq!(slot, ToolSlot::Unsupported(Unsupported::Unsupported));
        assert_eq!(slot.flag(), None);
    }

    #[test]
    fn any_other_word_is_refused() {
        // When
        let refused = serde_yaml::from_str::<ToolSlot>("none");

        // Then
        assert!(refused.is_err(), "`none` must not read as a tool slot");
    }
}
