//! Acceptance: a project-home session starts a session with any option the New-session form offers,
//! on its own host or another one, linked to itself as the orchestrator on whichever host holds
//! the new session (`#start-parity` 2/9).
//!
//! Feature doc: docs/ft/daemon/project-concept.md § Project-home tools.
//! Changeset: docs/dev/1-WIP/2026-10-25-start-parity-start-tool.md

mod support;

use std::path::Path;
use std::sync::Arc;

use support::{
    a_host, a_host_minting_a_routing_id_per_run, a_workspace_in, session_started_by,
    InProcessPeers, HOST_A, HOST_B, SILENT_HOST, THIS_PROJECT,
};
use tddy_rpc::Request;
use tddy_service::proto::exec_tools::{
    ExecToolService, ExecuteToolRequest, ExecuteToolResponse, ListExecToolsRequest,
};
use tddy_session_lifecycle::test_util::TEST_TOKEN;

const START_SESSION: &str = "StartSession";

struct World {
    a: support::Host,
    b: support::Host,
    home: String,
}

async fn a_world() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let a = a_host(HOST_A, &peers);
    let b = a_host(HOST_B, &peers);
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    World { a, b, home }
}

/// [`a_world`], whose orchestrator's daemon mints its routing id per run
/// (`daemon_instance_id_append_startup_timestamp`, the shipped desktop template): it answers the
/// common room under `host-a-<startup ms>` while keeping `host-a` as its durable id.
async fn a_world_on_a_per_run_routing_id() -> World {
    let peers = Arc::new(InProcessPeers::default());
    let (a, _a_routing_id) = a_host_minting_a_routing_id_per_run(HOST_A, &peers);
    let b = a_host(HOST_B, &peers);
    let home = a_workspace_in(&a.daemon, THIS_PROJECT).await;
    a.make_project_home(&home);
    World { a, b, home }
}

impl World {
    async fn home_calls(&self, tool: &str, args: serde_json::Value) -> ExecuteToolResponse {
        self.a
            .daemon
            .execute_tool(Request::direct(ExecuteToolRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.home.clone(),
                tool_name: tool.to_string(),
                args_json: args.to_string(),
                daemon_instance_id: String::new(),
                conversation_id: String::new(),
            }))
            .await
            .unwrap_or_else(|s| panic!("{tool} is served to the home session: {s}"))
            .into_inner()
    }

    /// The session `started` (a `StartSession` answer) begins: the start is followed on the home's
    /// host, which holds the start's ledger, until it succeeds.
    async fn started_session(&self, started: &ExecuteToolResponse) -> String {
        assert!(!started.is_error, "{}", started.error_message);
        session_started_by(&self.a.daemon, &self.home, &started.result_json).await
    }

    async fn start_session_schema_offered_to_home(&self) -> serde_json::Value {
        let tools = self
            .a
            .daemon
            .list_exec_tools(Request::direct(ListExecToolsRequest {
                session_token: TEST_TOKEN.to_string(),
                session_id: self.home.clone(),
                ..Default::default()
            }))
            .await
            .expect("the home session's tools are listed")
            .into_inner()
            .tools;
        let start = tools
            .iter()
            .find(|tool| tool.name == START_SESSION)
            .unwrap_or_else(|| {
                panic!(
                    "{START_SESSION} is offered to the home session; offered: {:?}",
                    tools.iter().map(|t| &t.name).collect::<Vec<_>>()
                )
            });
        serde_json::from_str(&start.input_schema_json).expect("the schema is JSON")
    }
}

fn changeset_of(sessions_base: &Path, session_id: &str) -> tddy_core::Changeset {
    tddy_core::read_changeset(&tddy_core::session_lifecycle::unified_session_dir_path(
        sessions_base,
        session_id,
    ))
    .expect("the started session has a changeset")
}

fn session_dir_exists(sessions_base: &Path, session_id: &str) -> bool {
    tddy_core::session_lifecycle::unified_session_dir_path(sessions_base, session_id).exists()
}

#[tokio::test]
async fn start_session_is_offered_with_every_eligible_host_and_the_daemons_recipes() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When
    let schema = world.start_session_schema_offered_to_home().await;

    // Then
    assert_eq!(
        schema["properties"]["daemon_instance_id"]["enum"],
        serde_json::json!(["", HOST_A, HOST_B, SILENT_HOST])
    );
    let mut recipes = vec![String::new()];
    recipes.extend(
        tddy_workflow_recipes::approval_policy::supported_workflow_recipe_cli_names()
            .iter()
            .map(|r| r.to_string()),
    );
    assert_eq!(
        schema["properties"]["recipe"]["enum"],
        serde_json::json!(recipes)
    );
}

#[tokio::test]
async fn start_session_starts_on_the_branch_it_names_linked_to_the_orchestrator() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When the home session starts a workspace on a branch it names
    let answer = world
        .home_calls(
            START_SESSION,
            serde_json::json!({
                "session_type": "workspace",
                "branch_worktree_intent": "new_branch_from_base",
                "new_branch_name": "orchestrated/child",
            }),
        )
        .await;
    let started = world.started_session(&answer).await;

    // Then the session is on host-a, on that branch, linked to the home session
    let changeset = changeset_of(world.a.sessions.path(), &started);
    assert_eq!(changeset.branch.as_deref(), Some("orchestrated/child"));
    assert_eq!(
        changeset.orchestrator_session_id.as_deref(),
        Some(world.home.as_str())
    );
    // And names no other host for it: the orchestrator runs where the session does
    assert_eq!(changeset.orchestrator_daemon_instance_id, None);
}

#[tokio::test]
async fn start_session_on_another_host_creates_the_session_there_linked_to_the_orchestrator() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When the home session starts a workspace naming host-b
    let answer = world
        .home_calls(
            START_SESSION,
            serde_json::json!({
                "session_type": "workspace",
                "daemon_instance_id": HOST_B,
                "branch_worktree_intent": "new_branch_from_base",
                "new_branch_name": "orchestrated/on-b",
            }),
        )
        .await;
    let started = world.started_session(&answer).await;

    // Then it exists on host-b only, linked to the home session in host-b's own record
    assert!(session_dir_exists(world.b.sessions.path(), &started));
    assert!(!session_dir_exists(world.a.sessions.path(), &started));
    let changeset = changeset_of(world.b.sessions.path(), &started);
    assert_eq!(changeset.branch.as_deref(), Some("orchestrated/on-b"));
    assert_eq!(
        changeset.orchestrator_session_id.as_deref(),
        Some(world.home.as_str())
    );
    // And that record names host-a as the orchestrator's host
    assert_eq!(
        changeset.orchestrator_daemon_instance_id.as_deref(),
        Some(HOST_A)
    );
}

#[tokio::test]
async fn a_start_records_the_orchestrators_durable_host_not_its_routing_id() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given the orchestrator's host mints its routing id per run, so the id it answers the
    // common room under dies with the process it was minted in
    let world = a_world_on_a_per_run_routing_id().await;

    // When the home session starts a workspace on host-b
    let answer = world
        .home_calls(
            START_SESSION,
            serde_json::json!({
                "session_type": "workspace",
                "daemon_instance_id": HOST_B,
                "branch_worktree_intent": "new_branch_from_base",
                "new_branch_name": "orchestrated/on-b",
            }),
        )
        .await;
    let started = world.started_session(&answer).await;

    // Then the record names the orchestrator's host by the id that survives its daemon's restart
    let changeset = changeset_of(world.b.sessions.path(), &started);
    assert_eq!(
        changeset.orchestrator_daemon_instance_id.as_deref(),
        Some(HOST_A),
        "the child must be able to reach its orchestrator after the orchestrator's daemon \
         restarts under a fresh routing id"
    );
}

#[tokio::test]
async fn a_branch_another_session_owns_is_reported_not_suffixed() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a session already on the branch
    let world = a_world().await;
    let args = serde_json::json!({
        "session_type": "workspace",
        "branch_worktree_intent": "new_branch_from_base",
        "new_branch_name": "orchestrated/taken",
    });
    let first = world.home_calls(START_SESSION, args.clone()).await;
    world.started_session(&first).await;

    // When the home session asks for the same branch again
    let second = world.home_calls(START_SESSION, args).await;

    // Then it is refused, naming the branch, rather than started on a suffixed one
    assert!(second.is_error);
    assert!(
        second.error_message.contains("orchestrated/taken"),
        "{}",
        second.error_message
    );
}

#[tokio::test]
async fn an_argument_the_form_does_not_offer_is_refused_by_name() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given
    let world = a_world().await;

    // When the home session names a local client's own checkout
    let refused = world
        .home_calls(
            START_SESSION,
            serde_json::json!({ "session_type": "workspace", "repo_path": "/home/me/checkout" }),
        )
        .await;

    // Then the tool refuses the argument by its name
    assert!(refused.is_error);
    assert!(
        refused.error_message.contains("repo_path"),
        "{}",
        refused.error_message
    );
}
