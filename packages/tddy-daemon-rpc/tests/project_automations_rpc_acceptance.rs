//! Acceptance: the operator lists a project's automations on this host with
//! `ProjectService.ListProjectAutomations`, read-only, for their own OS user (`#automations` 4/4).
//!
//! The automations are created as an orchestrator creates them — the real `CreateAutomation`
//! exec-tool call — or, for another OS user, straight in the host's store.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-web-list.md

mod support;

use std::sync::Arc;

use pretty_assertions::assert_eq;
use serde_json::json;
use support::{
    a_host_running_automations, a_workspace_in, Host, InProcessPeers, HOST_A, THIS_PROJECT,
};
use tddy_automations::{Action, NewAutomation, ProjectScope, Trigger};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest};
use tddy_service::proto::project::{
    ListProjectAutomationsRequest, ProjectAutomation, ProjectService,
};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const NOW: u64 = 1_796_200_000_000;
const MINUTE_MS: u64 = 60_000;

struct World {
    a: Host,
    main: String,
    child: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _bus) = a_host_running_automations(HOST_A, &peers, NOW);
    let main = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&main);
    let child = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    World { a, main, child }
}

impl World {
    /// Main creates a half-hourly message to the child, named `name`.
    async fn main_creates(&self, name: &str) {
        let answer = self
            .a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.main.clone(),
                tool_name: "CreateAutomation".to_string(),
                args_json: json!({
                    "name": name,
                    "trigger": { "kind": "interval", "every_secs": 1800 },
                    "action": { "kind": "post_message", "session_id": self.child, "text": "status?" }
                })
                .to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .expect("the exec-tool call is served")
            .into_inner();
        assert!(
            !answer.is_error,
            "CreateAutomation was refused: {}",
            answer.error_message
        );
    }

    async fn the_operator_lists(&self, project_id: &str) -> Vec<ProjectAutomation> {
        self.a
            .daemon
            .list_project_automations(Request::direct(ListProjectAutomationsRequest {
                session_token: TEST_TOKEN.to_string(),
                project_id: project_id.to_string(),
            }))
            .await
            .expect("ListProjectAutomations is answered")
            .into_inner()
            .automations
    }
}

#[tokio::test]
async fn a_projects_automations_are_listed_with_their_run_state() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world.main_creates("stack status").await;

    // When
    let listed = world.the_operator_lists(THIS_PROJECT).await;

    // Then
    assert_eq!(listed.len(), 1);
    let automation = &listed[0];
    assert_eq!(
        (
            automation.name.as_str(),
            automation.enabled,
            automation.trigger_summary.as_str(),
            automation.target_session_id.as_str(),
            automation.created_by_session_id.as_str(),
            automation.next_run_at_unix_ms,
        ),
        (
            "stack status",
            true,
            "every 30 min",
            world.child.as_str(),
            world.main.as_str(),
            Some(NOW + 30 * MINUTE_MS),
        )
    );
    assert_eq!(automation.last_run, None);
    assert_eq!(automation.pending, None);
}

#[tokio::test]
async fn another_users_automations_are_not_listed() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given an automation of another OS user, in the same project on this host
    let world = a_world().await;
    let store = world
        .a
        .daemon
        .connection()
        .automations()
        .expect("the host keeps automations");
    store
        .create(
            &ProjectScope {
                project_id: THIS_PROJECT.to_string(),
                os_user: "someone-else".to_string(),
            },
            NewAutomation {
                name: "theirs".to_string(),
                trigger: Trigger::Interval { every_secs: 3_600 },
                action: Action::PostMessage {
                    session_id: world.child.clone(),
                    text: "hello".to_string(),
                },
                enabled: true,
                created_by_session_id: world.main.clone(),
            },
            NOW,
        )
        .expect("the automation is created");

    // When
    let listed = world.the_operator_lists(THIS_PROJECT).await;

    // Then
    assert_eq!(listed, vec![]);
}

#[tokio::test]
async fn an_unknown_project_lists_none() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;
    world.main_creates("stack status").await;

    // When
    let listed = world
        .the_operator_lists("019d105b-ac0f-78d3-9a89-000000000000")
        .await;

    // Then
    assert_eq!(listed, vec![]);
}
