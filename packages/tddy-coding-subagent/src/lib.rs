//! A coding agent as a session subagent.
//!
//! Feature: docs/ft/daemon/session-agent-roster.md § Coding agents

pub use tddy_coding_subagent_api::api;

pub mod approval_routes;
pub mod parked_permissions;
mod permission_records;
pub mod permissions;
pub mod session;
pub mod user_permission_answers;

pub use crate::session::cancel::CancelHandle;
pub use approval_routes::ApprovalRoutes;
pub use parked_permissions::ParkedPermissions;
pub use permissions::DenyAndRecord;
pub use session::driven_sessions::DrivenCodingAgentSessions;
pub use session::CodingAgentSession;
pub use tddy_coding_subagent_api::api::catalog::{coding_agent_defs_from, CodingAgentDef};
pub use tddy_coding_subagent_api::api::confinement::{
    confinable_acp_agents, confinement_of_spec, refuse_unless_registry_confinable,
    refuse_unless_spec_confinable, Confinement,
};
pub use tddy_coding_subagent_api::api::launcher::{
    no_launch_hooks, AgentTransport, CodingAgentLaunch, CodingAgentLauncher, LaunchedAgent,
    CONVERSATION_ID_ENV, TDDY_TOOLS_MCP_ARG, TDDY_TOOLS_SERVER,
};
pub use tddy_coding_subagent_api::api::sessions::UsageReading;
pub use tddy_coding_subagent_api::api::transports::{
    permission_policy_of_spec, transport_and_policy_wire_of_spec, transport_of_spec,
    PermissionPolicy, Transport,
};
pub use user_permission_answers::{AnsweredBy, PermissionAnswering};
