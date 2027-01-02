//! `AddWorkItem` for a session that names a stack, through the daemon's handlers with the work
//! queue engine attached: it is accepted, whatever its recipe, and gains the new planned PR. The
//! refusals of a session naming no stack are `tddy-daemon-rpc`'s `add_work_item_unit_tests`.
//!
//! PRD: docs/ft/coder/pr-stacking.md § Manually adding a planned PR.

use std::sync::Arc;

use pretty_assertions::assert_eq;
use tddy_core::changeset::Changeset;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_daemon_rpc::test_util::TestDaemon;
use tddy_rpc::Request;
use tddy_service::proto::work_queue::{AddWorkItemRequest, WorkQueueService};
use tddy_session_lifecycle::cli_session_manager::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_work_queue::port::LocalWorkQueueEngine;

fn a_config() -> tddy_daemon_kernel::config::DaemonConfig {
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, "").unwrap();
    std::fs::write(
        dir.path().join("users.yaml"),
        "- github_user: \"u\"\n  os_user: \"u\"\n",
    )
    .unwrap();
    tddy_daemon_kernel::config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn a_service(sessions_base: std::path::PathBuf) -> TestDaemon {
    let config = a_config();
    let base = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver = Arc::new(move |_| Some(base.clone()));
    let user_resolver: SessionUserResolver =
        Arc::new(|token| (token == "valid").then(|| "u".to_string()));
    let daemon = TestDaemon::from_host(
        DaemonSessionHost::new(
            tddy_fs_testing::disk_fs(),
            config.clone(),
            sessions_base_resolver,
            sessions_base,
            user_resolver,
            None,
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            tddy_session_lifecycle::peer_routing::PeerRouting::local_only(&config),
            Arc::new(tddy_daemon_kernel::operator_channel::NoOperatorChannel),
            Arc::new(CliSessionManager::new(tddy_fs_testing::disk_fs())),
            tddy_agent_launch::host_coding_agents::no_coding_agents(std::sync::Arc::new(
                tddy_actions_testing::a_tool_host(tddy_fs_testing::disk_fs()).build(),
            )),
            tddy_session_lifecycle_testing::a_host_assembly(),
        )
        .with_session_tools(tddy_tool_engine::session_tools())
        .with_harness_profiles(std::sync::Arc::new(
            tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
        )),
    );
    daemon
        .handlers()
        .attach_work_queue_engine(Arc::new(LocalWorkQueueEngine));
    daemon
}

/// Give the session a work queue it owns (the shape `require_a_stack` admits).
fn a_session_naming_a_stack(session_dir: &std::path::Path, recipe: Option<&str>) {
    let changeset = Changeset {
        recipe: recipe.map(str::to_string),
        ..Changeset::default()
    };
    tddy_changeset_fixtures::work_queue_fixtures::write_changeset_with_stack(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        session_dir,
        changeset,
        Some(tddy_core::changeset::WorkQueue::default()),
    );
}

fn a_request(session_id: &str, title: &str) -> Request<AddWorkItemRequest> {
    Request::direct(AddWorkItemRequest {
        session_token: "valid".to_string(),
        session_id: session_id.to_string(),
        title: title.to_string(),
        description: String::new(),
        branch_suggestion: String::new(),
        parents: vec![],
        child_recipe: String::new(),
        stack: None,
    })
}

/// A session that names a stack is accepted (whatever its recipe) and gains the new planned PR.
#[tokio::test]
async fn add_work_item_succeeds_for_a_pr_stack_orchestrator_session() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let service = a_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "pr-stack-session-1");
    a_session_naming_a_stack(&session_dir, Some("pr-stack"));

    // When
    let result = service
        .add_work_item(a_request("pr-stack-session-1", "Add auth middleware"))
        .await;

    // Then
    let resp = result
        .expect("a pr-stack orchestrator session must be accepted")
        .into_inner();
    let parsed: serde_json::Value =
        serde_json::from_str(&resp.work_queue_json).expect("work_queue_json must be valid JSON");
    assert_eq!(parsed["nodes"][0]["node_id"], "n1");
    assert_eq!(parsed["nodes"][0]["title"], "Add auth middleware");
    assert_eq!(parsed["nodes"][0]["parents"], serde_json::json!([]));
    assert_eq!(
        tddy_changeset_fixtures::work_queue_fixtures::stack_on_disk(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            &session_dir
        )
        .nodes
        .len(),
        1
    );
}

/// A session that names a stack is accepted whatever its recipe — including a legacy alias
/// ("orchestrate-pr-stack") and including no pr-stack recipe at all.
#[tokio::test]
async fn add_work_item_succeeds_for_a_legacy_orchestrate_pr_stack_alias_session() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let service = a_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "legacy-orchestrator-session");
    a_session_naming_a_stack(&session_dir, Some("orchestrate-pr-stack"));

    // When
    let result = service
        .add_work_item(a_request(
            "legacy-orchestrator-session",
            "Add auth middleware",
        ))
        .await;

    // Then
    assert!(
        result.is_ok(),
        "a legacy orchestrate-pr-stack alias session must still be accepted"
    );
}
