//! The automation tools' own rules — their definitions, how arguments are read into the engine's
//! types before they reach the port, and the refusals they give before it is asked
//! (`#automations` 2/4).
//!
//! The automations are the daemon's: here the port is a fake that records what it was asked.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

use std::sync::Mutex;

use async_trait::async_trait;
use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use tddy_automations_api::api::model::{Action, AutomationPatch, NewAutomation, Trigger};
use tddy_tool_engine::automation_tools::{automation_tool_defs, execute_automation_tool};
use tddy_tool_engine::project_home_tools::project_home_offered_catalog;
use tddy_tool_engine_api::api::automation::AutomationToolPort;
use tddy_tool_engine_api::api::follow::{SessionActivity, ToolCallBodies, TranscriptItem};
use tddy_tool_engine_api::api::project_home::{
    ListProjectSessionsResult, ListedSession, ProjectHomePort, RefreshQueued, WorktreeEntry,
};
use tddy_tool_engine_api::api::start_ledger::{StartHandle, StartLedgerRecord};
use tddy_tool_engine_api::api::start_options::{StartOptions, StartOptionsQuery};
use tddy_tool_engine_api::api::start_session_args::StartSessionArgs;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_tool_engine_session_tools::tool_names::{
    AUTOMATION_TOOL_NAMES, CREATE_AUTOMATION, DELETE_AUTOMATION, LIST_AUTOMATIONS,
    UPDATE_AUTOMATION,
};
use tddy_tool_engine_session_tools::tool_rules::is_project_home_tool;
use tddy_worktree_service_rules::session_git_ops::PushIdentity;
use tddy_worktree_service_rules::session_target::{HomeCaller, SessionTarget, TargetRecord};

const MAIN: &str = "main-session";

fn main_calling() -> HomeCaller {
    HomeCaller {
        session_id: MAIN.to_string(),
        project_id: "proj-a".to_string(),
    }
}

/// What the port was asked.
#[derive(Debug, Clone, PartialEq)]
enum Asked {
    Create(NewAutomation),
    List,
    Update {
        automation_id: String,
        patch: AutomationPatch,
    },
    Delete {
        automation_id: String,
    },
}

#[derive(Default)]
struct FakeAutomations {
    asked: Mutex<Vec<Asked>>,
}

impl FakeAutomations {
    fn asked(&self) -> Vec<Asked> {
        self.asked.lock().unwrap().clone()
    }

    fn record(&self, asked: Asked) {
        self.asked.lock().unwrap().push(asked);
    }
}

#[async_trait]
impl AutomationToolPort for FakeAutomations {
    async fn create_automation(
        &self,
        _: &HomeCaller,
        request: NewAutomation,
    ) -> Result<Value, String> {
        self.record(Asked::Create(request));
        Ok(json!({ "automation_id": "a-1" }))
    }
    async fn list_automations(&self, _: &HomeCaller) -> Result<Value, String> {
        self.record(Asked::List);
        Ok(json!({ "automations": [] }))
    }
    async fn update_automation(
        &self,
        _: &HomeCaller,
        automation_id: &str,
        patch: AutomationPatch,
    ) -> Result<Value, String> {
        self.record(Asked::Update {
            automation_id: automation_id.to_string(),
            patch,
        });
        Ok(json!({ "automation_id": automation_id }))
    }
    async fn delete_automation(
        &self,
        _: &HomeCaller,
        automation_id: &str,
    ) -> Result<Value, String> {
        self.record(Asked::Delete {
            automation_id: automation_id.to_string(),
        });
        Ok(json!({ "automation_id": automation_id, "deleted": true }))
    }
}

#[async_trait]
impl ProjectHomePort for FakeAutomations {
    fn git_program(&self) -> anyhow::Result<tddy_git_exec_contract::GitProgram> {
        Ok(tddy_workspace_bins::git_stub::git_program())
    }

    fn worktree_files(
        &self,
    ) -> anyhow::Result<
        std::sync::Arc<dyn tddy_worktree_service_api::api::worktree_files::WorktreeFiles>,
    > {
        panic!("worktree_files: this suite reads no worktree")
    }

    async fn run_git_op(
        &self,
        _target: SessionTarget,
        _op: tddy_worktree_service_rules::session_git_ops::GitOp,
        _identity: PushIdentity,
    ) -> Result<
        tddy_worktree_service_rules::session_git_ops::GitOpOutcome,
        tddy_worktree_service_rules::session_git_ops::GitOpError,
    > {
        panic!("run_git_op: this suite runs no git operation")
    }

    async fn target_records(&self) -> anyhow::Result<Vec<TargetRecord>> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn list_sessions(&self, _: &str, _: &str) -> anyhow::Result<Vec<ListedSession>> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn list_peer_sessions(&self, _: &str, _: &str) -> ListProjectSessionsResult {
        ListProjectSessionsResult {
            sessions: Vec::new(),
            unreachable_hosts: Vec::new(),
        }
    }
    async fn start_session(
        &self,
        _: &str,
        _: &str,
        _: StartSessionArgs,
    ) -> anyhow::Result<StartHandle> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn get_session_start(&self, _: &str, _: &str) -> anyhow::Result<StartLedgerRecord> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn cancel_session_start(&self, _: &str, _: &str) -> anyhow::Result<()> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn push_identity(&self, _: &SessionTarget) -> anyhow::Result<PushIdentity> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn list_worktrees(&self, _: &str) -> anyhow::Result<Vec<WorktreeEntry>> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn session_activity(&self, _: &SessionTarget) -> anyhow::Result<SessionActivity> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn session_transcript(&self, _: &SessionTarget) -> anyhow::Result<Vec<TranscriptItem>> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn session_tool_call(
        &self,
        _: &SessionTarget,
        _: &str,
    ) -> anyhow::Result<Option<ToolCallBodies>> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn start_options(&self, _: &str, _: StartOptionsQuery) -> anyhow::Result<StartOptions> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn terminate_session(
        &self,
        _: &SessionTarget,
    ) -> anyhow::Result<tddy_tool_engine_api::api::project_home::TerminationAnswer> {
        anyhow::bail!("not used by the automation tools")
    }
    async fn refresh_worktree_disk_usage(
        &self,
        _: &str,
        _: Option<&str>,
    ) -> anyhow::Result<RefreshQueued> {
        anyhow::bail!("not used by the automation tools")
    }
}

async fn calling(port: &FakeAutomations, tool: &str, args: Value) -> ToolOutcome {
    execute_automation_tool(port, &main_calling(), tool, &args.to_string()).await
}

fn schema_of(name: &str) -> Value {
    let def = automation_tool_defs()
        .into_iter()
        .find(|def| def.name == name)
        .unwrap_or_else(|| panic!("{name} is defined"));
    serde_json::from_str(&def.input_schema_json).expect("the schema is JSON")
}

#[test]
fn the_four_automation_tools_are_offered_with_their_schemas() {
    // When
    let required: Vec<(String, Value)> = AUTOMATION_TOOL_NAMES
        .iter()
        .map(|name| (name.to_string(), schema_of(name)["required"].clone()))
        .collect();

    // Then
    assert_eq!(
        required,
        vec![
            (
                CREATE_AUTOMATION.to_string(),
                json!(["name", "trigger", "action"])
            ),
            (LIST_AUTOMATIONS.to_string(), Value::Null),
            (UPDATE_AUTOMATION.to_string(), json!(["automation_id"])),
            (DELETE_AUTOMATION.to_string(), json!(["automation_id"])),
        ]
    );
}

#[test]
fn the_automation_tools_are_offered_to_the_project_home_role() {
    // When
    let offered: Vec<String> = project_home_offered_catalog()
        .into_iter()
        .map(|def| def.name)
        .filter(|name| name.ends_with("Automation") || name.ends_with("Automations"))
        .collect();

    // Then
    assert_eq!(
        offered,
        AUTOMATION_TOOL_NAMES
            .iter()
            .map(|name| name.to_string())
            .collect::<Vec<_>>()
    );
    assert!(
        AUTOMATION_TOOL_NAMES
            .iter()
            .all(|name| is_project_home_tool(name)),
        "every automation tool passes the project-home tool gate"
    );
}

#[tokio::test]
async fn create_reads_a_cron_turn_into_the_engines_types_with_the_caller_as_creator() {
    // Given
    let port = FakeAutomations::default();

    // When
    let outcome = calling(
        &port,
        CREATE_AUTOMATION,
        json!({
            "name": "morning review",
            "trigger": { "kind": "cron", "expression": "0 9 * * 1-5" },
            "action": { "kind": "send_turn", "session_id": MAIN, "text": "review open PRs" }
        }),
    )
    .await;

    // Then
    assert!(!outcome.is_error, "{}", outcome.error_message);
    assert_eq!(
        port.asked(),
        vec![Asked::Create(NewAutomation {
            name: "morning review".to_string(),
            trigger: Trigger::Cron {
                expression: "0 9 * * 1-5".to_string()
            },
            action: Action::SendTurn {
                session_id: MAIN.to_string(),
                text: "review open PRs".to_string()
            },
            enabled: true,
            created_by_session_id: MAIN.to_string(),
        })]
    );
}

#[tokio::test]
async fn create_reads_a_disabled_interval_message() {
    // Given
    let port = FakeAutomations::default();

    // When
    let outcome = calling(
        &port,
        CREATE_AUTOMATION,
        json!({
            "name": "stack status",
            "trigger": { "kind": "interval", "every_secs": 1800 },
            "action": { "kind": "post_message", "session_id": "child-1", "text": "status?" },
            "enabled": false
        }),
    )
    .await;

    // Then
    assert!(!outcome.is_error, "{}", outcome.error_message);
    assert_eq!(
        port.asked(),
        vec![Asked::Create(NewAutomation {
            name: "stack status".to_string(),
            trigger: Trigger::Interval { every_secs: 1_800 },
            action: Action::PostMessage {
                session_id: "child-1".to_string(),
                text: "status?".to_string()
            },
            enabled: false,
            created_by_session_id: MAIN.to_string(),
        })]
    );
}

#[tokio::test]
async fn create_refuses_empty_text_and_unknown_kinds_before_the_port() {
    // Given
    let port = FakeAutomations::default();
    let a_turn = json!({ "kind": "send_turn", "session_id": MAIN, "text": "go" });
    let hourly = json!({ "kind": "interval", "every_secs": 3600 });
    let cases = [
        (json!({ "trigger": hourly, "action": a_turn }), "name"),
        (json!({ "name": "x", "action": a_turn }), "trigger"),
        (json!({ "name": "x", "trigger": hourly }), "action"),
        (
            json!({ "name": "x", "trigger": { "kind": "sometimes" }, "action": a_turn }),
            "sometimes",
        ),
        (
            json!({ "name": "x", "trigger": hourly, "action": { "kind": "explode", "session_id": MAIN } }),
            "explode",
        ),
        (
            json!({ "name": "x", "trigger": { "kind": "interval", "every_secs": "often" }, "action": a_turn }),
            "every_secs",
        ),
        (
            json!({ "name": "x", "trigger": hourly, "action": a_turn, "enabled": "yes" }),
            "enabled",
        ),
    ];

    for (args, says) in cases {
        // When
        let outcome = calling(&port, CREATE_AUTOMATION, args.clone()).await;

        // Then
        assert!(
            outcome.is_error && outcome.error_message.contains(says),
            "{args}: answered {} {:?}, not a refusal saying {says:?}",
            outcome.result_json,
            outcome.error_message
        );
    }
    assert_eq!(port.asked(), Vec::<Asked>::new());
}

#[tokio::test]
async fn update_hands_the_port_only_what_the_call_named() {
    // Given
    let port = FakeAutomations::default();

    // When
    let outcome = calling(
        &port,
        UPDATE_AUTOMATION,
        json!({ "automation_id": "a-1", "enabled": false }),
    )
    .await;

    // Then
    assert!(!outcome.is_error, "{}", outcome.error_message);
    assert_eq!(
        port.asked(),
        vec![Asked::Update {
            automation_id: "a-1".to_string(),
            patch: AutomationPatch {
                enabled: Some(false),
                ..AutomationPatch::default()
            },
        }]
    );
}

#[tokio::test]
async fn list_and_delete_reach_the_port() {
    // Given
    let port = FakeAutomations::default();

    // When
    let listed = calling(&port, LIST_AUTOMATIONS, json!({})).await;
    let deleted = calling(&port, DELETE_AUTOMATION, json!({ "automation_id": "a-1" })).await;

    // Then
    assert!(!listed.is_error && !deleted.is_error);
    assert_eq!(
        port.asked(),
        vec![
            Asked::List,
            Asked::Delete {
                automation_id: "a-1".to_string()
            }
        ]
    );
}

#[tokio::test]
async fn update_and_delete_require_the_automation_id() {
    // Given
    let port = FakeAutomations::default();

    for tool in [UPDATE_AUTOMATION, DELETE_AUTOMATION] {
        // When
        let outcome = calling(&port, tool, json!({ "enabled": true })).await;

        // Then
        assert!(
            outcome.is_error && outcome.error_message.contains("automation_id"),
            "{tool}: answered {} {:?}",
            outcome.result_json,
            outcome.error_message
        );
    }
    assert_eq!(port.asked(), Vec::<Asked>::new());
}
