//! Acceptance: `DescribeSessionStartOptions` answers a host's choices from the same RPCs the
//! New-session form fills its pickers from, on the home session's host or another
//! (`#start-parity` 5/9).
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.
//! Changeset: docs/dev/1-WIP/2026-10-25-start-parity-start-options.md

mod support;

use std::path::PathBuf;
use std::sync::Arc;

use support::{
    a_host, a_host_as_current_user, a_workspace_in, git, Host, InProcessPeers, HOST_A, HOST_B,
    THIS_PROJECT,
};
use tddy_rpc::Request;
use tddy_service::proto::catalog::{
    CatalogService, ListAgentModelsRequest, ListAgentsRequest, ListSubagentsRequest,
};
use tddy_service::proto::exec_tools::{ExecToolService, ExecuteToolRequest, ExecuteToolResponse};
use tddy_service::proto::project::{ListProjectBranchesRequest, ProjectService};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const DESCRIBE: &str = "DescribeSessionStartOptions";

struct World {
    a: Host,
    b: Host,
    home: String,
    _operator_home: Option<tempfile::TempDir>,
}

async fn a_world() -> World {
    a_world_with(a_host).await
}

/// A world whose host A reaches no derived host: its operator home has no SSH config and
/// the caller has no Coder account (`#remote-shell` 11/11).
async fn a_world_reaching_no_derived_host() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, operator_home) = support::a_host_with_operator_home(HOST_A, &peers);
    let b = a_host(HOST_B, &peers);
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    World {
        a,
        b,
        home,
        _operator_home: Some(operator_home),
    }
}

/// The same world, with host A's daemon mapping the test user to the OS user this process runs as,
/// so that the agent catalogue's model probe runs as a user that resolves on this machine.
async fn a_world_as_current_user() -> World {
    a_world_with(a_host_as_current_user).await
}

async fn a_world_with(host_a: fn(&str, &Arc<InProcessPeers>) -> Host) -> World {
    let peers = Arc::new(InProcessPeers::default());
    let a = host_a(HOST_A, &peers);
    let b = a_host(HOST_B, &peers);
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    World {
        a,
        b,
        home,
        _operator_home: None,
    }
}

impl World {
    async fn options(&self, query: serde_json::Value) -> serde_json::Value {
        let response: ExecuteToolResponse = self
            .a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.home.clone(),
                tool_name: DESCRIBE.to_string(),
                args_json: query.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .unwrap_or_else(|s| panic!("{DESCRIBE} is served to the home session: {s}"))
            .into_inner();
        assert!(!response.is_error, "{}", response.error_message);
        serde_json::from_str(&response.result_json).expect("JSON result")
    }
}

fn project_repo_of(host: &Host) -> PathBuf {
    let project = tddy_projects::project_storage::find_project(
        &host.sessions.path().join("projects"),
        THIS_PROJECT,
    )
    .unwrap()
    .expect("the project is registered");
    PathBuf::from(project.main_repo_path)
}

fn strings(value: &serde_json::Value) -> Vec<String> {
    value
        .as_array()
        .expect("an array")
        .iter()
        .map(|v| v.as_str().unwrap().to_string())
        .collect()
}

#[tokio::test]
async fn the_agents_offered_are_the_hosts_agent_catalog() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given what the form's agent picker is filled from
    let world = a_world().await;
    let catalog = world
        .a
        .daemon
        .list_agents(Request::direct(ListAgentsRequest {}))
        .await
        .unwrap()
        .into_inner()
        .agents;

    // When
    let options = world.options(serde_json::json!({})).await;

    // Then
    let offered: Vec<(String, String)> = options["agents"]
        .as_array()
        .unwrap()
        .iter()
        .map(|a| {
            (
                a["id"].as_str().unwrap().to_string(),
                a["label"].as_str().unwrap().to_string(),
            )
        })
        .collect();
    let expected: Vec<(String, String)> = catalog.into_iter().map(|a| (a.id, a.label)).collect();
    assert_eq!(offered, expected);
}

#[tokio::test]
async fn the_subagents_offered_are_qualified_by_their_host() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given what the form's agent picker is filled from
    let world = a_world().await;
    let catalog = world
        .a
        .daemon
        .list_subagents(Request::direct(ListSubagentsRequest {}))
        .await
        .unwrap()
        .into_inner()
        .subagents;

    // When
    let options = world.options(serde_json::json!({})).await;

    // Then
    let expected: Vec<String> = catalog
        .into_iter()
        .map(|s| format!("{}@{}", s.name, HOST_A))
        .collect();
    assert_eq!(strings(&options["subagents"]), expected);
}

#[tokio::test]
async fn the_models_offered_are_the_catalogs_models_for_the_session_types_agent() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given what the form's model picker is filled from for a claude-cli session
    let world = a_world_as_current_user().await;
    let catalog = world
        .a
        .daemon
        .list_agent_models(Request::direct(ListAgentModelsRequest {
            session_token: TEST_TOKEN.to_string(),
            agent: "claude-cli".to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("the catalog lists claude-cli's models")
        .into_inner();

    // When
    let options = world
        .options(serde_json::json!({ "session_type": "claude-cli" }))
        .await;

    // Then
    assert_eq!(options["models"]["default"], catalog.default_model);
    let offered: Vec<String> = options["models"]["choices"]
        .as_array()
        .unwrap()
        .iter()
        .map(|m| m["id"].as_str().unwrap().to_string())
        .collect();
    let expected: Vec<String> = catalog.models.into_iter().map(|m| m.id).collect();
    assert_eq!(offered, expected);
}

#[tokio::test]
async fn another_hosts_branches_are_that_hosts_project_checkout() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a branch only host-b's checkout of the project has
    let world = a_world().await;
    let repo_b = project_repo_of(&world.b);
    git(&repo_b, &["branch", "only-on-b"]);
    git(&repo_b, &["push", "-q", "origin", "only-on-b"]);
    let b_branches = world
        .b
        .daemon
        .list_project_branches(Request::direct(ListProjectBranchesRequest {
            session_token: TEST_TOKEN.to_string(),
            project_id: THIS_PROJECT.to_string(),
            daemon_instance_id: String::new(),
        }))
        .await
        .expect("host-b lists its branches")
        .into_inner()
        .branches;

    // When the home session describes host-b, and its own host
    let on_b = world
        .options(serde_json::json!({ "daemon_instance_id": HOST_B }))
        .await;
    let on_a = world.options(serde_json::json!({})).await;

    // Then host-b's answer is host-b's list, and host-a's does not have the branch
    assert_eq!(strings(&on_b["branches"]), b_branches);
    assert!(strings(&on_b["branches"])
        .iter()
        .any(|b| b.ends_with("only-on-b")));
    assert!(!strings(&on_a["branches"])
        .iter()
        .any(|b| b.ends_with("only-on-b")));
    assert_eq!(on_b["daemon_instance_id"], HOST_B);
}

#[tokio::test]
async fn a_host_with_no_accounts_attached_answers_its_provider_routes_as_unavailable() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a host that keeps no credential vaults, so no accounts were attached to it
    let world = a_world().await;

    // When the home session asks, for a claude-cli session on one provider account, which accounts
    // can run it and what models the account serves (naming the account keeps the agent catalogue's
    // probe out of this answer)
    let options = world
        .options(serde_json::json!({
            "session_type": "claude-cli",
            "provider_account_id": "acct-1"
        }))
        .await;

    // Then no account is offered and no model is listed, and the answer names why for each rather
    // than offering none silently
    assert_eq!(options["provider_routes"], serde_json::json!([]));
    assert!(
        options["provider_routes_unavailable"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "{options}"
    );
    assert_eq!(options["models"]["choices"], serde_json::json!([]));
    assert!(
        options["models_unavailable"]
            .as_str()
            .is_some_and(|reason| !reason.is_empty()),
        "{options}"
    );
}

#[tokio::test]
async fn describe_session_start_options_lists_each_agents_levels() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a host whose coding agents are the built-in specs
    let world = a_world().await;

    // When
    let options = world.options(serde_json::json!({})).await;

    // Then — claude's levels, under the session type that starts it, and no entry for an agent
    // whose spec declares none (`#orchestrators` 3/11)
    let entries = options["effort_levels"]
        .as_array()
        .expect("effort_levels is a list")
        .clone();
    let entry_for = |session_type: &str| {
        entries
            .iter()
            .find(|entry| entry["session_type"] == session_type)
            .cloned()
    };
    assert_eq!(
        entry_for("claude-cli"),
        Some(serde_json::json!({
            "session_type": "claude-cli",
            "default": "",
            "levels": ["low", "medium", "high", "xhigh", "max"],
        }))
    );
    assert_eq!(entry_for("opencode-cli"), None);
}

// ---------------------------------------------------------------------------
// `#remote-shell` 11/11 — the derived hosts a host reaches are offered
// ---------------------------------------------------------------------------

#[tokio::test]
async fn the_derived_hosts_are_offered_and_the_list_is_answered() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a host whose operator reaches no derived host (no SSH config, no Coder account)
    let world = a_world_reaching_no_derived_host().await;

    // When
    let options = world.options(serde_json::json!({})).await;

    // Then the list is there and was answered — empty because the host reaches none, with no
    // excuse standing in for an answer (parity with `ListDerivedHosts` is green's, over a host
    // whose operator has an SSH config)
    assert_eq!(
        (
            options["derived_hosts"].as_array().map(Vec::len),
            options["derived_hosts_unavailable"].as_str(),
        ),
        (Some(0), Some(""))
    );
}
