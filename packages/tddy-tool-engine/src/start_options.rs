//! `DescribeSessionStartOptions`: the per-host choices behind `StartSession`'s arguments, answered
//! from the same RPCs the web's New-session form fills its pickers from (`#start-parity` 5/9).
//!
//! The closed lists — session types, recipes, permission modes, hosts — are enums in `StartSession`'s
//! own schema. What depends on a host and on other choices (the agents a host offers, the models of
//! one agent or provider account, the branches of the project's checkout there) is asked for here,
//! when the agent needs it, rather than frozen into a schema that would go stale.
//!
//! A list that could not be answered is empty, and its `*_unavailable` field says why; a list that
//! was answered has an empty reason. The reason is never a silent stand-in for the list.
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.

use serde_json::json;

use crate::project_home_tools::tool_def;
use tddy_tool_engine_contract::ToolDef;

pub(crate) use tddy_tool_engine_api::api::start_options::StartOptionsQuery;
pub(crate) use tddy_tool_engine_session_tools::tool_names::DESCRIBE_SESSION_START_OPTIONS;

/// The tool's definition. Every argument is optional, and each is described.
pub fn start_options_tool_def() -> ToolDef {
    tool_def(
        DESCRIBE_SESSION_START_OPTIONS,
        "Describe the choices a StartSession call can make on a host: its agents, the models of an agent or of a provider account, the provider accounts that can run a session type's harness, its SSH config hosts, its subagents, and the branches of this project's checkout there. Narrow it with session_type, agent or provider_account_id. An empty daemon_instance_id is this host. daemon_instance_id in the answer names the host that answered; a list that could not be answered is empty and its *_unavailable field says why. An SSH or Coder host's `usable` means it is listed as startable, not probed: a reachable-looking host can still fail the start.",
        json!({
            "type": "object",
            "properties": {
                "daemon_instance_id": {
                    "type": "string",
                    "description": "The host to describe, as ListProjectSessions reports it in its daemon_instance_id; empty for this host."
                },
                "session_type": {
                    "type": "string",
                    "description": "The session type the start is for. Its harness decides the provider accounts offered, and a coding agent's session type's models are its agent's. Any other session type names its agent instead."
                },
                "agent": {
                    "type": "string",
                    "description": "The agent whose models to list, as the catalogue names it: a tool session's agent, or a CLI session type."
                },
                "provider_account_id": {
                    "type": "string",
                    "description": "A connected provider account whose models to list, instead of the agent's vendor's."
                }
            },
            "additionalProperties": false
        }),
    )
}
