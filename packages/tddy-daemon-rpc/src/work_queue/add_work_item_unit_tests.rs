#![cfg(test)]
// Test-only module (included as `#[cfg(test)] mod`): real disk stays out of the
// fs-port production guard, which only reads file-local markers.
//! Unit tests: `WorkQueueRpcHandler::add_work_item` — the stack guard (`require_a_stack`,
//! `#orchestrators` 12/12 B9) refusing a session that names no stack, whatever its recipe,
//! before its stack is touched. There is no first-write create on the session-addressed path.
//!
//! PRD: docs/ft/coder/pr-stacking.md § Manually adding a planned PR.
//! Changeset: docs/dev/1-WIP/pr-stack-manual-add-planned-pr.md.

use std::sync::Arc;

use super::WorkQueueRpcHandler;
use tddy_core::changeset::Changeset;
use tddy_core::session_lifecycle::unified_session_dir_path;
use tddy_daemon_kernel::{SessionUserResolver, SessionsBaseResolver};
use tddy_rpc::Request;
use tddy_service::proto::work_queue::{AddWorkItemRequest, WorkQueueService};
use tddy_session_lifecycle::cli_session_manager::CliSessionManager;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::WorkQueueServiceImpl;

fn make_unit_config() -> tddy_daemon_kernel::config::DaemonConfig {
    let yaml = "";
    let dir = tempfile::tempdir().unwrap();
    let path = dir.path().join("config.yaml");
    std::fs::write(&path, yaml).unwrap();
    std::fs::write(
        std::path::Path::new(&(path))
            .parent()
            .expect("a config directory")
            .join("users.yaml"),
        "- github_user: \"u\"\n  os_user: \"u\"\n",
    )
    .unwrap();
    tddy_daemon_kernel::config::DaemonConfig::load_on(&tddy_fs_testing::DiskFs, &path).unwrap()
}

fn make_unit_stack_service(
    sessions_base: std::path::PathBuf,
) -> WorkQueueServiceImpl<WorkQueueRpcHandler> {
    WorkQueueServiceImpl::new(Arc::new(WorkQueueRpcHandler::from_host(
        &make_unit_connection(sessions_base),
    )))
}

pub(super) fn make_unit_connection(sessions_base: std::path::PathBuf) -> DaemonSessionHost {
    let config = make_unit_config();
    let base = sessions_base.clone();
    let sessions_base_resolver: SessionsBaseResolver = Arc::new(move |_| Some(base.clone()));
    let user_resolver: SessionUserResolver = Arc::new(|token| {
        if token == "valid" {
            Some("u".to_string())
        } else {
            None
        }
    });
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
        tddy_agent_launch::host_coding_agents::no_coding_agents(&tddy_fs_testing::disk_fs()),
        tddy_sandbox_testing::a_sandbox_ports(),
    )
    .with_harness_profiles(std::sync::Arc::new(
        tddy_discovery_api::api::harness_profile::DirectoryHarnessProfiles,
    ))
}

fn write_unit_changeset(session_dir: &std::path::Path, recipe: Option<&str>) {
    let changeset = Changeset {
        recipe: recipe.map(str::to_string),
        ..Changeset::default()
    };
    tddy_changeset_fixtures::work_queue_fixtures::write_changeset_with_stack(
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
        session_dir,
        changeset,
        None,
    );
}

/// Give the session a work queue it owns (the shape `require_a_stack` admits).
fn write_unit_changeset_naming_a_store_stack(
    _sessions_base: &std::path::Path,
    session_dir: &std::path::Path,
    _session_id: &str,
    recipe: Option<&str>,
) {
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

/// A session whose changeset `recipe` is `"tdd"` and which names no stack must be refused
/// before its stack is ever touched, saying the session has no work queue.
#[tokio::test]
async fn add_work_item_rejects_a_session_whose_recipe_is_not_pr_stack() {
    // Given — a plain "tdd" session, not a pr-stack orchestrator
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_stack_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "tdd-session-1");
    write_unit_changeset(&session_dir, Some("tdd"));

    // When
    let result = service
        .add_work_item(a_request("tdd-session-1", "Add auth middleware"))
        .await;

    // Then
    let err = result.expect_err("a session naming no stack must be refused");
    assert_eq!(err.code, tddy_rpc::Code::FailedPrecondition);
    assert!(
        err.message().contains("has no work queue"),
        "the refusal must say the session has no work queue, got: {}",
        err.message()
    );
    assert_eq!(
        tddy_core::changeset::read_session_stack(
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
            &session_dir
        )
        .unwrap(),
        None,
        "the rejected session must not gain a queue"
    );
}

/// A session with no `recipe` set at all (legacy/never-tagged changeset) names no stack
/// either, and must be refused the same way.
#[tokio::test]
async fn add_work_item_rejects_a_session_with_no_recipe_set() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_stack_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "no-recipe-session");
    write_unit_changeset(&session_dir, None);

    // When
    let result = service
        .add_work_item(a_request("no-recipe-session", "Add auth middleware"))
        .await;

    // Then
    let err = result.expect_err("a session naming no stack must be refused");
    assert_eq!(err.code, tddy_rpc::Code::FailedPrecondition);
    assert!(
        err.message().contains("has no work queue"),
        "the refusal must say the session has no work queue, got: {}",
        err.message()
    );
}

/// A `pr-stack`-recipe session that names no stack is refused too: the recipe no longer
/// creates a stack on first write (the removed path, `#orchestrators` 12/12 B9).
#[tokio::test]
async fn add_work_item_rejects_a_pr_stack_recipe_session_that_names_no_stack() {
    // Given — a "pr-stack" recipe session whose changeset names no stack
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_stack_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "pr-stack-no-stack-1");
    write_unit_changeset(&session_dir, Some("pr-stack"));

    // When
    let result = service
        .add_work_item(a_request("pr-stack-no-stack-1", "Add auth middleware"))
        .await;

    // Then
    let err = result.expect_err("a session naming no stack must be refused, whatever its recipe");
    assert_eq!(err.code, tddy_rpc::Code::FailedPrecondition);
    assert!(
        err.message().contains("has no work queue"),
        "the refusal must say the session has no work queue, got: {}",
        err.message()
    );
}

/// A session that names a stack is accepted (whatever its recipe) and gains the new planned PR.
#[tokio::test]
async fn add_work_item_succeeds_for_a_pr_stack_orchestrator_session() {
    // Given
    let temp = tempfile::tempdir().unwrap();
    let service = make_unit_stack_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "pr-stack-session-1");
    write_unit_changeset_naming_a_store_stack(
        temp.path(),
        &session_dir,
        "pr-stack-session-1",
        Some("pr-stack"),
    );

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
    let service = make_unit_stack_service(temp.path().to_path_buf());
    let session_dir = unified_session_dir_path(temp.path(), "legacy-orchestrator-session");
    write_unit_changeset_naming_a_store_stack(
        temp.path(),
        &session_dir,
        "legacy-orchestrator-session",
        Some("orchestrate-pr-stack"),
    );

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
