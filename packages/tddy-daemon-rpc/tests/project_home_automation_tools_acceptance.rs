//! Acceptance: an orchestrator manages its project's automations on this host through the
//! automation tools, and the daemon's engine runs them (`#automations` 2/4).
//!
//! The host keeps a notification log and an automations store; the orchestrators' calls are the
//! real exec-tool calls their tddy-tools makes, and the assertions read the answers' JSON. The
//! engine is the host's own, ticked at a `now` the test names.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_running_automations, a_workspace_in, Host, InProcessPeers, HOST_A, OTHER_PROJECT,
    THIS_PROJECT,
};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_activity::session_notifications::SessionNotificationBus;
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const CREATE_AUTOMATION: &str = "CreateAutomation";
const LIST_AUTOMATIONS: &str = "ListAutomations";
const UPDATE_AUTOMATION: &str = "UpdateAutomation";
const DELETE_AUTOMATION: &str = "DeleteAutomation";

/// The "now" the host's store is opened at, and every automation in these tests is created at.
const NOW: u64 = 1_796_200_000_000;
const MINUTE_MS: u64 = 60_000;

struct World {
    a: Host,
    _bus: Arc<SessionNotificationBus>,
    /// The project's main session.
    main: String,
    /// Another orchestrator of the project.
    orchestrator: String,
    /// A session of the project that is no orchestrator, and holds no live agent.
    child: String,
    /// A session of another project.
    stranger: String,
}

/// One host: the project's main, a second orchestrator, a child of the project, and a session of
/// another project.
async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, bus) = a_host_running_automations(HOST_A, &peers, NOW);
    let main = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&main);
    let orchestrator = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    records_role(&a, &orchestrator, "orchestrator");
    let child = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    let stranger = a_workspace_in(&a.daemon, OTHER_PROJECT).await;
    World {
        a,
        _bus: bus,
        main,
        orchestrator,
        child,
        stranger,
    }
}

fn records_role(host: &Host, session_id: &str, role: &str) {
    let dir =
        tddy_core::session_lifecycle::unified_session_dir_path(host.sessions.path(), session_id);
    let mut meta = tddy_core::read_session_metadata(&dir).unwrap();
    meta.session_role = Some(role.to_string());
    tddy_core::session_metadata::write_session_metadata(&dir, &meta).unwrap();
}

fn result_of(answer: &ExecuteToolResponse) -> Value {
    serde_json::from_str(&answer.result_json)
        .unwrap_or_else(|e| panic!("the answer is JSON ({e}): {}", answer.result_json))
}

impl World {
    async fn call_as(&self, caller: &str, tool: &str, args: Value) -> ExecuteToolResponse {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: caller.to_string(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .expect("the exec-tool call is served")
            .into_inner()
    }

    /// `caller` creates a half-hourly automation posting `text` to `target`; the automation as
    /// answered.
    async fn creates_a_half_hourly_message(&self, caller: &str, target: &str, text: &str) -> Value {
        let answer = self
            .call_as(
                caller,
                CREATE_AUTOMATION,
                json!({
                    "name": "stack status",
                    "trigger": { "kind": "interval", "every_secs": 1800 },
                    "action": { "kind": "post_message", "session_id": target, "text": text }
                }),
            )
            .await;
        assert!(
            !answer.is_error,
            "CreateAutomation was refused: {}",
            answer.error_message
        );
        result_of(&answer)
    }

    async fn lists_as(&self, caller: &str) -> Vec<Value> {
        let answer = self.call_as(caller, LIST_AUTOMATIONS, json!({})).await;
        assert!(
            !answer.is_error,
            "ListAutomations was refused: {}",
            answer.error_message
        );
        result_of(&answer)["automations"]
            .as_array()
            .cloned()
            .expect("the answer lists automations")
    }

    fn the_engine(&self) -> Arc<tddy_automations::AutomationEngine> {
        self.a
            .daemon
            .handlers()
            .automation_engine()
            .expect("the host runs automations")
    }
}

#[tokio::test]
async fn an_orchestrator_creates_and_lists_an_automation() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When
    let created = world
        .creates_a_half_hourly_message(&world.main, &world.child, "status?")
        .await;

    // Then
    assert_eq!(created["name"], json!("stack status"));
    assert_eq!(created["created_by_session_id"], json!(world.main));
    assert_eq!(
        created["state"]["next_run_at_unix_ms"],
        json!(NOW + 30 * MINUTE_MS)
    );
    let listed = world.lists_as(&world.main).await;
    assert_eq!(listed, vec![created]);
}

#[tokio::test]
async fn any_orchestrator_of_the_project_manages_another_ones_automation() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given main's automation
    let world = a_world().await;
    let created = world
        .creates_a_half_hourly_message(&world.main, &world.child, "status?")
        .await;
    let id = created["automation_id"]
        .as_str()
        .expect("an id")
        .to_string();

    // When the other orchestrator lists, disables and deletes it
    let listed = world.lists_as(&world.orchestrator).await;
    let disabled = world
        .call_as(
            &world.orchestrator,
            UPDATE_AUTOMATION,
            json!({ "automation_id": id, "enabled": false }),
        )
        .await;
    let deleted = world
        .call_as(
            &world.orchestrator,
            DELETE_AUTOMATION,
            json!({ "automation_id": id }),
        )
        .await;

    // Then
    assert_eq!(listed.len(), 1);
    assert!(!disabled.is_error, "{}", disabled.error_message);
    assert_eq!(result_of(&disabled)["enabled"], json!(false));
    assert!(!deleted.is_error, "{}", deleted.error_message);
    assert_eq!(world.lists_as(&world.main).await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_session_that_is_not_an_orchestrator_is_refused() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When
    let answer = world
        .call_as(
            &world.child,
            CREATE_AUTOMATION,
            json!({
                "name": "sneaky",
                "trigger": { "kind": "interval", "every_secs": 60 },
                "action": { "kind": "send_turn", "session_id": world.main, "text": "hi" }
            }),
        )
        .await;

    // Then
    assert!(
        answer.is_error,
        "a child may not create automations: {}",
        answer.result_json
    );
    assert_eq!(world.lists_as(&world.main).await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_target_in_another_project_is_refused_naming_it() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When
    let answer = world
        .call_as(
            &world.main,
            CREATE_AUTOMATION,
            json!({
                "name": "elsewhere",
                "trigger": { "kind": "interval", "every_secs": 1800 },
                "action": { "kind": "post_message", "session_id": world.stranger, "text": "hi" }
            }),
        )
        .await;

    // Then
    assert!(
        answer.is_error && answer.error_message.contains(&world.stranger),
        "answered {} {:?}",
        answer.result_json,
        answer.error_message
    );
    assert_eq!(world.lists_as(&world.main).await, Vec::<Value>::new());
}

#[tokio::test]
async fn a_due_run_for_a_session_without_a_live_agent_is_recorded_as_skipped() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given main's half-hourly message to a child that holds no live agent
    let world = a_world().await;
    world
        .creates_a_half_hourly_message(&world.main, &world.child, "status?")
        .await;

    // When the engine runs at the due time
    world.the_engine().tick(NOW + 30 * MINUTE_MS).await;

    // Then the run is recorded as skipped, and the next one is due half an hour later
    let listed = world.lists_as(&world.main).await;
    assert_eq!(
        listed[0]["state"]["last_run"],
        json!({
            "at_unix_ms": NOW + 30 * MINUTE_MS,
            "outcome": "skipped",
            "reason": "target_stopped"
        })
    );
    assert_eq!(
        listed[0]["state"]["next_run_at_unix_ms"],
        json!(NOW + 60 * MINUTE_MS)
    );
}
