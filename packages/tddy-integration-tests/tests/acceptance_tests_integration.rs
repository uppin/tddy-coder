//! Integration tests for the acceptance-tests workflow with MockBackend.
//!
//! Migrated from Workflow to WorkflowEngine.

mod common;

use std::sync::Arc;
use tddy_core::changeset::read_changeset_on;
use tddy_core::workflow::graph::ExecutionStatus;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{GoalId, MockBackend, SharedBackend, WorkflowEngine};
use tddy_workflow_recipes::parse_acceptance_tests_response;

use common::{ctx_acceptance_tests, run_plan, temp_dir_with_git_repo, write_changeset_for_session};

/// Plan output as JSON (tddy-tools submit format).
const PLAN_JSON_OUTPUT: &str = "{\"goal\":\"plan\",\"prd\":\"# Feature PRD\\n\\n## Summary\\nUser authentication system with login and logout.\\n\\n## Testing Plan\\n\\n### Test Level\\nIntegration - changes how auth component interacts with session storage.\\n\\n### Acceptance Tests\\n- [ ] **Integration**: Login stores session token (packages/auth/tests/session.it.rs)\\n- [ ] **Integration**: Logout clears session (packages/auth/tests/session.it.rs)\\n\\n## TODO\\n\\n- [ ] Create auth module\\n- [ ] Implement login endpoint\"}";

/// Acceptance-tests output as JSON (tddy-tools submit format).
const ACCEPTANCE_TESTS_JSON_OUTPUT: &str = r#"{"goal":"acceptance-tests","summary":"Created 2 acceptance tests. All failing (Red state) as expected.","tests":[{"name":"login_stores_session_token","file":"packages/auth/tests/session.it.rs","line":15,"status":"failing"},{"name":"logout_clears_session","file":"packages/auth/tests/session.it.rs","line":28,"status":"failing"}]}"#;

#[tokio::test]
async fn acceptance_tests_workflow_reads_session_dir_and_invokes_backend_with_resumed_session() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("at-plan-dir-1");
    std::fs::write(
        session_dir.join("PRD.md"),
        "# PRD\n## Testing Plan\n- Test 1",
    )
    .expect("write PRD");
    write_changeset_for_session(&session_dir, "sess-resume-123");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(ACCEPTANCE_TESTS_JSON_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!("tddy-at-engine-1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let context = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let result = engine
        .run_goal(&GoalId::new("acceptance-tests"), context)
        .await
        .unwrap();

    // Then
    assert!(
        !matches!(result.status, ExecutionStatus::Error(_)),
        "acceptance-tests should succeed: {:?}",
        result.status
    );

    let session = engine
        .get_session(&result.session_id)
        .await
        .unwrap()
        .unwrap();
    let output_str: String = session.context.get_sync("output").unwrap();

    // When
    let output = parse_acceptance_tests_response(&output_str).expect("parse output");
    assert!(output.summary.contains("Created 2 acceptance tests"));
    assert_eq!(output.tests.len(), 2);
    assert_eq!(output.tests[0].name, "login_stores_session_token");
    assert_eq!(output.tests[0].file, "packages/auth/tests/session.it.rs");
    assert_eq!(output.tests[0].status, "failing");

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

#[tokio::test]
async fn acceptance_tests_workflow_transitions_through_acceptance_testing_to_ready_states() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("at-plan-dir-2");
    std::fs::write(session_dir.join("PRD.md"), "# PRD\n## Testing Plan").expect("write PRD");
    write_changeset_for_session(&session_dir, "sess-456");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(ACCEPTANCE_TESTS_JSON_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!("tddy-at-engine-2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let context = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let result = engine
        .run_goal(&GoalId::new("acceptance-tests"), context)
        .await
        .unwrap();

    // Then
    assert!(
        !matches!(result.status, ExecutionStatus::Error(_)),
        "acceptance-tests should succeed: {:?}",
        result.status
    );

    // When
    let changeset =
        read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset should exist");
    assert_eq!(
        changeset.state.current,
        WorkflowState::new("AcceptanceTestsReady"),
        "changeset state should be AcceptanceTestsReady"
    );

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

#[tokio::test]
async fn acceptance_tests_workflow_returns_error_when_session_dir_missing_prd() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("at-plan-dir-no-prd");
    std::fs::write(session_dir.join(".session"), "sess-789").expect("write .session");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    let storage_dir =
        std::env::temp_dir().join(format!("tddy-at-engine-no-prd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let context = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let result = engine
        .run_goal(&GoalId::new("acceptance-tests"), context)
        .await;

    // Then
    assert!(result.is_err(), "expected Error when PRD missing, got Ok");

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

#[tokio::test]
async fn acceptance_tests_workflow_returns_error_when_session_file_missing() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("at-plan-dir-no-session");
    std::fs::write(session_dir.join("PRD.md"), "# PRD\n## Testing Plan").expect("write PRD");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    let storage_dir =
        std::env::temp_dir().join(format!("tddy-at-engine-no-session-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let context = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let result = engine
        .run_goal(&GoalId::new("acceptance-tests"), context)
        .await;

    // Then
    assert!(
        result.is_err(),
        "expected Error when changeset missing, got Ok"
    );

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

#[tokio::test]
async fn acceptance_tests_workflow_passes_goal_allowlist_to_invoke_request() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("at-allowlist-test");
    std::fs::write(session_dir.join("PRD.md"), "# PRD\n## Testing Plan").expect("write PRD");
    write_changeset_for_session(&session_dir, "sess-allowlist");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(ACCEPTANCE_TESTS_JSON_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-at-engine-allowlist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend.clone()),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let context = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let _ = engine
        .run_goal(&GoalId::new("acceptance-tests"), context)
        .await
        .unwrap();

    let invocations = backend.invocations();

    // Then
    assert!(!invocations.is_empty(), "backend should have been invoked");
    let req = invocations.last().unwrap();
    assert_eq!(
        req.goal_id,
        tddy_core::GoalId::new("acceptance-tests"),
        "InvokeRequest should have goal_id acceptance-tests"
    );

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

#[tokio::test]
async fn plan_workflow_passes_goal_to_invoke_request() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_JSON_OUTPUT);

    let output_dir =
        std::env::temp_dir().join(format!("tddy-plan-allowlist-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-plan-engine-allowlist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend.clone()),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let _ = run_plan(&engine, "Build auth", &output_dir, None)
        .await
        .unwrap();

    let invocations = backend.invocations();

    // Then
    assert!(!invocations.is_empty(), "backend should have been invoked");
    let req = invocations.last().unwrap();
    assert_eq!(
        req.goal_id,
        tddy_core::GoalId::new("plan"),
        "InvokeRequest should have goal_id plan"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
}

#[tokio::test]
async fn acceptance_tests_workflow_writes_acceptance_tests_md_to_session_dir() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("at-writes-md");
    std::fs::write(session_dir.join("PRD.md"), "# PRD\n## Testing Plan").expect("write PRD");
    write_changeset_for_session(&session_dir, "sess-writes-md");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(ACCEPTANCE_TESTS_JSON_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-at-engine-writes-md-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let context = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let _ = engine
        .run_goal(&GoalId::new("acceptance-tests"), context)
        .await
        .unwrap();

    let md_path = session_dir.join("acceptance-tests.md");

    // Then
    assert!(
        md_path.exists(),
        "acceptance-tests.md should be written to plan directory, path: {}",
        md_path.display()
    );
    let content = std::fs::read_to_string(&md_path).expect("read acceptance-tests.md");
    assert!(
        content.contains("login_stores_session_token"),
        "acceptance-tests.md should contain test names"
    );
    assert!(
        content.contains("failing"),
        "acceptance-tests.md should contain test status"
    );
    assert!(
        content.contains("How to run tests"),
        "acceptance-tests.md should contain How to run tests section"
    );
    assert!(
        content.contains("Prerequisite actions"),
        "acceptance-tests.md should contain Prerequisite actions section"
    );
    assert!(
        content.contains("How to run a single or selected tests"),
        "acceptance-tests.md should contain How to run a single or selected tests section"
    );

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

#[tokio::test]
async fn plan_workflow_writes_session_file_to_output_directory() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_JSON_OUTPUT);

    let output_dir =
        std::env::temp_dir().join(format!("tddy-planning-session-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-session-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let (output_path, _) = run_plan(&engine, "Build auth", &output_dir, None)
        .await
        .expect("planning should succeed");

    let changeset_path = output_path.join("changeset.yaml");

    // Then
    assert!(changeset_path.exists(), "changeset.yaml should exist");
    let content = std::fs::read_to_string(&changeset_path).expect("read changeset.yaml");
    assert!(content.contains("sessions:"));
    assert!(content.contains("plan"));
    assert!(content.contains("state:"));

    let _ = std::fs::remove_dir_all(&output_dir);
}
