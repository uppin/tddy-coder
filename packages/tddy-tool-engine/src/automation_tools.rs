//! `CreateAutomation`, `ListAutomations`, `UpdateAutomation`, `DeleteAutomation`: an orchestrator
//! manages its project's automations on this host (`#automations` 2/4).
//!
//! An automation is a trigger (`cron`, `interval`) and an action (`send_turn`, `post_message`),
//! kept per project and run by the daemon's engine (`tddy_automations`). These tools read the
//! arguments into the engine's own types — an unknown `kind` is refused naming it, before the port
//! is asked — and the port, the daemon's, checks the caller, the target and the limits.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_automations::{AutomationPatch, NewAutomation};
use tddy_worktree_service::session_target::HomeCaller;

use crate::catalog::ToolDef;
use crate::project_home_tools::{tool_def, ProjectHomePort};
use crate::ToolOutcome;

pub const CREATE_AUTOMATION: &str = "CreateAutomation";
pub const LIST_AUTOMATIONS: &str = "ListAutomations";
pub const UPDATE_AUTOMATION: &str = "UpdateAutomation";
pub const DELETE_AUTOMATION: &str = "DeleteAutomation";

/// The four automation tools, in the order the catalog lists them.
pub const AUTOMATION_TOOL_NAMES: [&str; 4] = [
    CREATE_AUTOMATION,
    LIST_AUTOMATIONS,
    UPDATE_AUTOMATION,
    DELETE_AUTOMATION,
];

/// The refusal of a port that keeps no automations.
pub const NO_AUTOMATIONS: &str = "this host keeps no automations";

/// Whether `name` is one of the four automation tools.
pub fn is_automation_tool(name: &str) -> bool {
    AUTOMATION_TOOL_NAMES.contains(&name)
}

/// The trigger's schema, shared by create and update.
fn trigger_schema() -> Value {
    json!({
        "type": "object",
        "description": "When it runs: {\"kind\":\"cron\",\"expression\":\"0 9 * * 1-5\"} (5 fields, this host's local time) or {\"kind\":\"interval\",\"every_secs\":1800} (60 to 604800).",
        "properties": {
            "kind": { "type": "string", "enum": ["cron", "interval"] },
            "expression": { "type": "string" },
            "every_secs": { "type": "integer", "minimum": 60, "maximum": 604800 }
        },
        "required": ["kind"]
    })
}

/// The action's schema, shared by create and update.
fn action_schema() -> Value {
    json!({
        "type": "object",
        "description": "What it does: {\"kind\":\"send_turn\",\"session_id\":S,\"text\":T} gives S's agent a turn (held until S is idle); {\"kind\":\"post_message\",\"session_id\":S,\"text\":T} posts T to S's inbox from the automation's creator. S is a session of this project on this host; text is at most 8 KiB.",
        "properties": {
            "kind": { "type": "string", "enum": ["send_turn", "post_message"] },
            "session_id": { "type": "string" },
            "text": { "type": "string" }
        },
        "required": ["kind", "session_id", "text"]
    })
}

/// The four tools' definitions.
pub fn automation_tool_defs() -> Vec<ToolDef> {
    vec![
        tool_def(
            CREATE_AUTOMATION,
            "Create an automation of this project on this host: a trigger and an action the daemon runs. Any orchestrator of the project can list, update and delete it; at most 32 per project per host.",
            json!({
                "type": "object",
                "properties": {
                    "name": { "type": "string", "description": "A short name for the operator." },
                    "trigger": trigger_schema(),
                    "action": action_schema(),
                    "enabled": { "type": "boolean", "default": true }
                },
                "required": ["name", "trigger", "action"]
            }),
        ),
        tool_def(
            LIST_AUTOMATIONS,
            "List this project's automations on this host, with their next run, last run and any run waiting for its target to become idle.",
            json!({ "type": "object", "properties": {} }),
        ),
        tool_def(
            UPDATE_AUTOMATION,
            "Change an automation: any of its name, trigger, action and enabled. A new trigger counts from now; a new target or disabling drops a waiting run.",
            json!({
                "type": "object",
                "properties": {
                    "automation_id": { "type": "string" },
                    "name": { "type": "string" },
                    "trigger": trigger_schema(),
                    "action": action_schema(),
                    "enabled": { "type": "boolean" }
                },
                "required": ["automation_id"]
            }),
        ),
        tool_def(
            DELETE_AUTOMATION,
            "Delete an automation of this project.",
            json!({
                "type": "object",
                "properties": { "automation_id": { "type": "string" } },
                "required": ["automation_id"]
            }),
        ),
    ]
}

/// What the tools need from the daemon: its automations store, scoped to the caller's project and
/// OS user, with the caller's role, the target and the limits checked there.
///
/// Every default refuses, so a port that keeps no automations need not name them.
#[async_trait]
pub trait AutomationToolPort: ProjectHomePort {
    /// Create `request` for `home`; answers the automation.
    async fn create_automation(
        &self,
        home: &HomeCaller,
        request: NewAutomation,
    ) -> Result<Value, String> {
        let _ = (home, request);
        Err(NO_AUTOMATIONS.to_string())
    }

    /// `home`'s project's automations; answers `{automations}`.
    async fn list_automations(&self, home: &HomeCaller) -> Result<Value, String> {
        let _ = home;
        Err(NO_AUTOMATIONS.to_string())
    }

    /// Apply `patch` to `automation_id`; answers the automation.
    async fn update_automation(
        &self,
        home: &HomeCaller,
        automation_id: &str,
        patch: AutomationPatch,
    ) -> Result<Value, String> {
        let _ = (home, automation_id, patch);
        Err(NO_AUTOMATIONS.to_string())
    }

    /// Delete `automation_id`; answers `{automation_id, deleted: true}`.
    async fn delete_automation(
        &self,
        home: &HomeCaller,
        automation_id: &str,
    ) -> Result<Value, String> {
        let _ = (home, automation_id);
        Err(NO_AUTOMATIONS.to_string())
    }
}

/// Run one of the four automation tools for `home`. A malformed argument — a missing name, an
/// unknown trigger or action kind, a field of the wrong type — is refused naming it, and the port
/// is not asked. `CreateAutomation`'s creator is the calling session.
pub async fn execute_automation_tool(
    port: &dyn AutomationToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> ToolOutcome {
    let _ = (port, home, tool_name, args_json);
    // TODO(engine): implement
    todo!("execute_automation_tool")
}
