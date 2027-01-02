//! `CreateAutomation`, `ListAutomations`, `UpdateAutomation`, `DeleteAutomation`: an orchestrator
//! manages its project's automations on this host (`#automations` 2/4, 3/4).
//!
//! An automation is a trigger (`cron`, `interval`, `event`) and an action (`send_turn`,
//! `post_message`, `stop_session`, `resume_session`),
//! kept per project and run by the daemon's engine (`tddy_automations`). These tools read the
//! arguments into the engine's own types — an unknown `kind` is refused naming it, before the port
//! is asked — and the port, the daemon's, checks the caller, the target and the limits.
//!
//! Feature: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

use async_trait::async_trait;
use serde_json::{json, Value};
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::automations_api::model::{Action, AutomationPatch, NewAutomation, Trigger};
use crate::project_home_tools::{tool_def, ProjectHomePort};
use crate::ToolOutcome;
use tddy_tool_engine_contract::ToolDef;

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
        "description": "When it runs: {\"kind\":\"cron\",\"expression\":\"0 9 * * 1-5\"} (5 fields, this host's local time), {\"kind\":\"interval\",\"every_secs\":1800} (60 to 604800), or {\"kind\":\"event\",\"kinds\":[\"became_idle\"],\"session_ids\":[S],\"delay_secs\":600,\"cancel_on\":[\"became_active\"]}: when a session of session_ids reports an event of one of kinds (the kinds a session watch takes, except activity, trunk_commit, work_queue and github_pr), run at once, or delay_secs later (0 to 86400; a further matching event of the session restarts the delay). cancel_on: kinds whose event of that session cancels the waiting run; defaults to [\"became_active\"] when kinds is exactly [\"became_idle\"], else none.",
        "properties": {
            "kind": { "type": "string", "enum": ["cron", "interval", "event"] },
            "expression": { "type": "string" },
            "every_secs": { "type": "integer", "minimum": 60, "maximum": 604800 },
            "kinds": { "type": "array", "items": { "type": "string" } },
            "session_ids": { "type": "array", "items": { "type": "string" } },
            "delay_secs": { "type": "integer", "minimum": 0, "maximum": 86400 },
            "cancel_on": { "type": "array", "items": { "type": "string" } }
        },
        "required": ["kind"]
    })
}

/// The action's schema, shared by create and update.
fn action_schema() -> Value {
    json!({
        "type": "object",
        "description": "What it does: {\"kind\":\"send_turn\",\"session_id\":S,\"text\":T} gives S's agent a turn (held until S is idle); {\"kind\":\"post_message\",\"session_id\":S,\"text\":T} posts T to S's inbox from the automation's creator. {\"kind\":\"stop_session\",\"session_id\":S} stops S as TerminateSession does, and {\"kind\":\"resume_session\",\"session_id\":S,\"text\":T?} resumes it as ResumeSession does, then gives it T as its first turn; both run when due whatever S is doing (a stopped S is skipped by stop_session, a running S by resume_session). S is a session of this project on this host; text is at most 8 KiB, and required by send_turn and post_message only.",
        "properties": {
            "kind": { "type": "string", "enum": ["send_turn", "post_message", "stop_session", "resume_session"] },
            "session_id": { "type": "string" },
            "text": { "type": "string" }
        },
        "required": ["kind", "session_id"]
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
    match answer(port, home, tool_name, args_json).await {
        Ok(value) => ToolOutcome::ok(value.to_string()),
        Err(message) => ToolOutcome::err(format!("{tool_name}: {message}")),
    }
}

/// The JSON `tool_name` answers for `args_json`, from the port.
async fn answer(
    port: &dyn AutomationToolPort,
    home: &HomeCaller,
    tool_name: &str,
    args_json: &str,
) -> Result<Value, String> {
    if !is_automation_tool(tool_name) {
        return Err(format!("unknown automation tool: {tool_name}"));
    }
    let args: Value =
        serde_json::from_str(args_json).map_err(|e| format!("invalid args_json: {e}"))?;
    match tool_name {
        CREATE_AUTOMATION => {
            let request = NewAutomation {
                name: required_string(&args, "name", "a short name for the operator")?,
                trigger: trigger_argument(&args)?
                    .ok_or_else(|| "trigger is required: when it runs".to_string())?,
                action: action_argument(&args)?
                    .ok_or_else(|| "action is required: what it does".to_string())?,
                enabled: enabled_argument(&args)?.unwrap_or(true),
                created_by_session_id: home.session_id.clone(),
            };
            port.create_automation(home, request).await
        }
        LIST_AUTOMATIONS => port.list_automations(home).await,
        UPDATE_AUTOMATION => {
            port.update_automation(
                home,
                &automation_id_argument(&args)?,
                AutomationPatch {
                    name: optional_string(&args, "name")?,
                    trigger: trigger_argument(&args)?,
                    action: action_argument(&args)?,
                    enabled: enabled_argument(&args)?,
                },
            )
            .await
        }
        _ => {
            port.delete_automation(home, &automation_id_argument(&args)?)
                .await
        }
    }
}

/// A required, non-empty string argument.
fn required_string(args: &Value, field: &str, says: &str) -> Result<String, String> {
    match string_argument(args, field)? {
        Some(value) if !value.trim().is_empty() => Ok(value),
        _ => Err(format!("{field} is required: {says}")),
    }
}

/// An optional string argument: `None` when the call does not name it; a value of another type is
/// refused naming the field.
fn optional_string(args: &Value, field: &str) -> Result<Option<String>, String> {
    string_argument(args, field)
}

/// A string argument: `None` when absent, `Some` when a string, a refusal naming `field` when a
/// value of another type.
fn string_argument(args: &Value, field: &str) -> Result<Option<String>, String> {
    match args.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(value)) => Ok(Some(value.clone())),
        Some(other) => Err(format!("{field} must be text, not {other}")),
    }
}

/// `automation_id`: the automation the call names, as `ListAutomations` returned it.
fn automation_id_argument(args: &Value) -> Result<String, String> {
    match args.get("automation_id").and_then(Value::as_str) {
        Some(automation_id) if !automation_id.is_empty() => Ok(automation_id.to_string()),
        _ => {
            Err("automation_id is required: the automation_id ListAutomations returned".to_string())
        }
    }
}

/// `enabled`: `Some` when the call names it, `None` when it does not.
fn enabled_argument(args: &Value) -> Result<Option<bool>, String> {
    match args.get("enabled") {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Bool(enabled)) => Ok(Some(*enabled)),
        Some(other) => Err(format!("enabled must be true or false, not {other}")),
    }
}

/// The trigger, as the call named it; absent, `None`.
fn trigger_argument(args: &Value) -> Result<Option<Trigger>, String> {
    match args.get("trigger") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => Ok(Some(trigger_of(value)?)),
    }
}

/// One trigger argument. The kind is read first, so an unknown kind is named as itself.
fn trigger_of(value: &Value) -> Result<Trigger, String> {
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("trigger must name a kind (cron, interval, event), not {value}"))?;
    match kind {
        "cron" => {
            let expression = value
                .get("expression")
                .and_then(Value::as_str)
                .ok_or_else(|| {
                    "a cron trigger needs the expression: a 5-field cron expression".to_string()
                })?;
            Ok(Trigger::Cron {
                expression: expression.to_string(),
            })
        }
        "interval" => {
            let every_secs = value
                .get("every_secs")
                .and_then(Value::as_u64)
                .ok_or_else(|| {
                    "an interval trigger needs every_secs: a whole number of seconds".to_string()
                })?;
            Ok(Trigger::Interval { every_secs })
        }
        "event" => Ok(Trigger::Event {
            kinds: string_list(value, "kinds")?.unwrap_or_default(),
            session_ids: string_list(value, "session_ids")?.unwrap_or_default(),
            delay_secs: match value.get("delay_secs") {
                None | Some(Value::Null) => 0,
                Some(delay) => delay.as_u64().ok_or_else(|| {
                    format!("delay_secs must be a whole number of seconds, not {delay}")
                })?,
            },
            cancel_on: string_list(value, "cancel_on")?,
        }),
        other => Err(format!(
            "unknown trigger kind {other:?}: kinds are cron, interval, event"
        )),
    }
}

/// A list of strings of `value`: `None` when absent, a refusal naming `field` for anything else.
fn string_list(value: &Value, field: &str) -> Result<Option<Vec<String>>, String> {
    match value.get(field) {
        None | Some(Value::Null) => Ok(None),
        Some(Value::Array(items)) => items
            .iter()
            .map(|item| {
                item.as_str()
                    .map(str::to_string)
                    .ok_or_else(|| format!("{field} must list text, not {item}"))
            })
            .collect::<Result<Vec<_>, _>>()
            .map(Some),
        Some(other) => Err(format!("{field} must be a list of text, not {other}")),
    }
}

/// The action, as the call named it; absent, `None`.
fn action_argument(args: &Value) -> Result<Option<Action>, String> {
    match args.get("action") {
        None | Some(Value::Null) => Ok(None),
        Some(value) => Ok(Some(action_of(value)?)),
    }
}

/// One action argument. The kind is read first, so an unknown kind is named as itself.
fn action_of(value: &Value) -> Result<Action, String> {
    const KINDS: &str = "send_turn, post_message, stop_session, resume_session";
    let kind = value
        .get("kind")
        .and_then(Value::as_str)
        .ok_or_else(|| format!("action must name a kind ({KINDS}), not {value}"))?;
    if !KINDS.split(", ").any(|known| known == kind) {
        return Err(format!("unknown action kind {kind:?}: kinds are {KINDS}"));
    }
    let session_id = value
        .get("session_id")
        .and_then(Value::as_str)
        .ok_or_else(|| "an action needs the session_id of the session it acts on".to_string())?
        .to_string();
    let text = string_argument(value, "text")?;
    match kind {
        "stop_session" => Ok(Action::StopSession { session_id }),
        "resume_session" => Ok(Action::ResumeSession { session_id, text }),
        _ => {
            let text = text.ok_or_else(|| {
                "an action needs the text it delivers: an empty one delivers nothing".to_string()
            })?;
            if text.trim().is_empty() {
                return Err("an action's text must not be empty".to_string());
            }
            Ok(if kind == "send_turn" {
                Action::SendTurn { session_id, text }
            } else {
                Action::PostMessage { session_id, text }
            })
        }
    }
}
