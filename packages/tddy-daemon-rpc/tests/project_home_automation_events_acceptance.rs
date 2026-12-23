//! Acceptance: an orchestrator asks for the retired "stop main ten minutes after it goes idle" as
//! an automation, and the host's engine arms, disarms and runs it on main's events
//! (`#automations` 3/4).
//!
//! The orchestrator's calls are the real exec-tool calls; main's events are handed to the host's
//! own engine as its event feed hands them, at a `now` the test names.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-event-triggers.md

mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use serde_json::{json, Value};
use support::{
    a_host_running_automations, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_automations::{ProjectScope, SessionEvent};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_session_lifecycle::test_util::{test_config, TEST_TOKEN, TEST_USER};

const NOW: u64 = 1_796_200_000_000;
const MINUTE_MS: u64 = 60_000;

struct World {
    a: Host,
    main: String,
    os_user: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _bus) = a_host_running_automations(HOST_A, &peers, NOW);
    let main = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&main);
    let os_user = test_config()
        .os_user_for_github(TEST_USER)
        .expect("the test user maps to an OS user");
    World { a, main, os_user }
}

fn result_of(answer: &ExecuteToolResponse) -> Value {
    serde_json::from_str(&answer.result_json)
        .unwrap_or_else(|e| panic!("the answer is JSON ({e}): {}", answer.result_json))
}

impl World {
    async fn calls(&self, tool: &str, args: Value) -> ExecuteToolResponse {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.main.clone(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .expect("the exec-tool call is served")
            .into_inner()
    }

    /// Main asks to be stopped ten minutes after it goes idle; the automation's id.
    async fn asks_to_be_stopped_ten_minutes_after_it_goes_idle(&self) -> String {
        let answer = self
            .calls(
                "CreateAutomation",
                json!({
                    "name": "stop idle main",
                    "trigger": {
                        "kind": "event",
                        "kinds": ["became_idle"],
                        "session_ids": [self.main],
                        "delay_secs": 600
                    },
                    "action": { "kind": "stop_session", "session_id": self.main }
                }),
            )
            .await;
        assert!(
            !answer.is_error,
            "CreateAutomation was refused: {}",
            answer.error_message
        );
        result_of(&answer)["automation_id"]
            .as_str()
            .expect("an id")
            .to_string()
    }

    async fn the_automation(&self) -> Value {
        let answer = self.calls("ListAutomations", json!({})).await;
        assert!(
            !answer.is_error,
            "ListAutomations was refused: {}",
            answer.error_message
        );
        result_of(&answer)["automations"][0].clone()
    }

    /// Main's `kind` event reaches the host's engine at `now`.
    async fn main_reports(&self, kind: &str, now: u64) {
        self.the_engine()
            .on_session_event(
                &SessionEvent {
                    scope: ProjectScope {
                        project_id: THIS_PROJECT.to_string(),
                        os_user: self.os_user.clone(),
                    },
                    session_id: self.main.clone(),
                    kind: kind.to_string(),
                },
                now,
            )
            .await;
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
async fn mains_became_idle_arms_the_stop_an_orchestrator_asked_for() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world
        .asks_to_be_stopped_ten_minutes_after_it_goes_idle()
        .await;

    // When
    world.main_reports("became_idle", NOW).await;

    // Then
    assert_eq!(
        world.the_automation().await["armed"],
        json!([{ "session_id": world.main, "due_at_unix_ms": NOW + 10 * MINUTE_MS }])
    );
}

#[tokio::test]
async fn main_becoming_active_before_then_disarms_it() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given main's armed idle-stop
    let world = a_world().await;
    world
        .asks_to_be_stopped_ten_minutes_after_it_goes_idle()
        .await;
    world.main_reports("became_idle", NOW).await;

    // When main starts a turn four minutes later
    world
        .main_reports("became_active", NOW + 4 * MINUTE_MS)
        .await;

    // Then
    assert_eq!(world.the_automation().await.get("armed"), None);
}

#[tokio::test]
async fn the_armed_stop_runs_when_due_and_finds_a_main_with_no_live_agent_stopped() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given main's armed idle-stop — main here holds no live agent
    let world = a_world().await;
    world
        .asks_to_be_stopped_ten_minutes_after_it_goes_idle()
        .await;
    world.main_reports("became_idle", NOW).await;

    // When ten minutes pass
    world.the_engine().tick(NOW + 10 * MINUTE_MS).await;

    // Then the run is recorded as skipped, and nothing stays armed
    let automation = world.the_automation().await;
    assert_eq!(
        automation["state"]["last_run"],
        json!({
            "at_unix_ms": NOW + 10 * MINUTE_MS,
            "outcome": "skipped",
            "reason": "target_stopped"
        })
    );
    assert_eq!(automation.get("armed"), None);
}
