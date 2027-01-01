//! What a host names to offer, confine, launch and talk to a coding agent, without running one.
//!
//! Feature: docs/ft/daemon/session-agent-roster.md § Coding agents

pub mod approvals;
pub mod catalog;
pub mod confinement;
pub mod headless;
pub mod launcher;
pub mod sessions;
pub mod transports;

pub use approvals::{ApprovalRouting, ParkedRequest, PermissionParking};
pub use catalog::{coding_agent_defs_from, CodingAgentDef};
pub use confinement::{
    confinable_acp_agents, confinement_of_spec, refuse_unless_registry_confinable,
    refuse_unless_spec_confinable, Confinement,
};
pub use headless::HeadlessConversationFiles;
pub use launcher::{
    no_launch_hooks, AgentTransport, CodingAgentLaunch, CodingAgentLauncher, LaunchedAgent,
    CONVERSATION_ID_ENV, SESSION_TOKEN_ENV, TDDY_TOOLS_MCP_ARG, TDDY_TOOLS_SERVER,
};
pub use sessions::{
    AcpConversationOpening, CodingAgentConversation, CodingAgentSessions, UsageReading,
};
pub use transports::{
    permission_policy_of_spec, transport_and_policy_wire_of_spec, transport_of_spec,
    PermissionPolicy, Transport,
};
