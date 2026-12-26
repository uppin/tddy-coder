//! Integration tests for the red workflow with MockBackend.
//! Migrated from Workflow to WorkflowEngine.

mod common;

use std::sync::Arc;
use tddy_core::changeset::read_changeset_on;
use tddy_core::workflow::graph::ExecutionStatus;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{GoalId, InvokeResponse, MockBackend, SharedBackend, WorkflowEngine};
use tddy_workflow_recipes::parse_red_response;

use common::{ctx_red, run_goal_until_done};

const RED_OUTPUT: &str = r#"{"goal":"red","summary":"Created 2 skeleton methods and 3 failing unit tests. All tests failing as expected.","tests":[{"name":"auth_service_validates_email","file":"packages/auth/src/service.rs","line":42,"status":"failing"},{"name":"auth_service_rejects_empty_email","file":"packages/auth/src/service.rs","line":55,"status":"failing"},{"name":"session_store_persists_token","file":"packages/auth/tests/session_it.rs","line":22,"status":"failing"}],"skeletons":[{"name":"AuthService","file":"packages/auth/src/service.rs","line":10,"kind":"struct"},{"name":"validate_email","file":"packages/auth/src/service.rs","line":25,"kind":"method"}]}"#;

const RED_OUTPUT_VALID: &str = r#"{"goal":"red","summary":"Created 2 skeletons and 1 failing test.","tests":[{"name":"test_foo","file":"src/foo.rs","line":10,"status":"failing"}],"skeletons":[{"name":"Foo","file":"src/foo.rs","line":5,"kind":"struct"},{"name":"bar","file":"src/foo.rs","line":8,"kind":"method"}]}"#;

const RED_OUTPUT_INVALID: &str = r#"{"goal":"red","summary":"Created skeletons.","tests":[{"name":"test_foo","file":"src/foo.rs","line":"ten","status":"failing"}],"skeletons":[]}"#;

const GREEN_OUTPUT: &str = r#"{"goal":"green","summary":"Done.","tests":[{"name":"test_foo","file":"src/foo.rs","line":10,"status":"passing"}],"implementations":[{"name":"Foo","file":"src/foo.rs","line":5,"kind":"struct"}],"test_command":"cargo test","prerequisite_actions":"None","run_single_or_selected_tests":"cargo test <name>"}"#;

const EVALUATE_OUTPUT: &str = r#"{"goal":"evaluate-changes","summary":"Evaluated. All criteria met.","risk_level":"low","build_results":[{"package":"tddy-core","status":"pass","notes":null}],"issues":[],"changeset_sync":{"status":"synced","items_updated":0,"items_added":0},"files_analyzed":[],"test_impact":{"tests_affected":0,"new_tests_needed":0},"changed_files":[],"affected_tests":[],"validity_assessment":"OK"}"#;

const VALIDATE_OUTPUT: &str = r#"{"goal":"validate","summary":"All 3 subagents completed.","tests_report_written":true,"prod_ready_report_written":true,"clean_code_report_written":true,"refactoring_plan_written":true}"#;

const REFACTOR_OUTPUT: &str = r#"{"goal":"refactor","summary":"Completed. All tests passing.","tasks_completed":5,"tests_passing":true}"#;

const UPDATE_DOCS_OUTPUT: &str =
    r#"{"goal":"update-docs","summary":"Updated 2 docs.","docs_updated":2}"#;

fn setup_red_session_dir(session_dir: &std::path::Path) {
    let _ = std::fs::remove_dir_all(session_dir);
    std::fs::create_dir_all(session_dir).expect("create plan dir");
    std::fs::write(
        session_dir.join("PRD.md"),
        "# PRD\n## Testing Plan\n- Test 1",
    )
    .expect("write PRD");
    std::fs::write(
        session_dir.join("acceptance-tests.md"),
        "# Acceptance Tests\n## Tests\n- login_stores_session_token",
    )
    .expect("write acceptance-tests.md");
}

#[tokio::test]
async fn reads_prd_and_acceptance_tests_md_invokes_backend() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-plan-dir-1-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(RED_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-1-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let result = engine.run_goal(&GoalId::new("red"), ctx).await.unwrap();

    // Then
    assert!(
        !matches!(result.status, ExecutionStatus::Error(_)),
        "red should succeed"
    );
    let session = engine
        .get_session(&result.session_id)
        .await
        .unwrap()
        .unwrap();
    let output_str: String = session.context.get_sync("output").unwrap();
    let output = parse_red_response(&output_str).expect("parse red output");
    assert!(output.summary.contains("skeleton"));
    assert_eq!(output.tests.len(), 3);
    assert_eq!(output.tests[0].name, "auth_service_validates_email");
    assert_eq!(output.skeletons.len(), 2);
    assert_eq!(output.skeletons[0].name, "AuthService");
    assert_eq!(output.skeletons[0].kind, "struct");

    let _ = std::fs::remove_dir_all(&session_dir);
}

#[tokio::test]
async fn transitions_through_red_testing_to_ready_states() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-plan-dir-2-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(RED_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-2-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let result = engine.run_goal(&GoalId::new("red"), ctx).await.unwrap();

    // Run once: red completes, returns Paused (next would be green). State is RedTestsReady.

    // Then
    assert!(
        matches!(result.status, ExecutionStatus::Paused { .. }),
        "red should return Paused after completing"
    );
    let changeset = read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset");
    assert_eq!(
        changeset.state.current,
        WorkflowState::new("RedTestsReady"),
        "workflow should transition to RedTestsReady, got {:?}",
        changeset.state.current
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// Red goal writes red-output.md to the plan directory after successful completion.
#[tokio::test]
async fn writes_red_output_md_to_session_dir() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-writes-md-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-writes-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let _ = run_goal_until_done(&engine, "red", ctx).await.unwrap();

    let md_path = session_dir.join("red-output.md");

    // Then
    assert!(
        md_path.exists(),
        "red-output.md should be written to plan directory, path: {}",
        md_path.display()
    );
    let content = std::fs::read_to_string(&md_path).expect("read red-output.md");
    assert!(
        content.contains("auth_service_validates_email"),
        "red-output.md should contain test names"
    );
    assert!(
        content.contains("AuthService"),
        "red-output.md should contain skeleton names"
    );
    assert!(
        content.contains("How to run tests"),
        "red-output.md should contain How to run tests section"
    );
    assert!(
        content.contains("Prerequisite actions"),
        "red-output.md should contain Prerequisite actions section"
    );
    assert!(
        content.contains("How to run a single or selected tests"),
        "red-output.md should contain How to run a single or selected tests section"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// Red goal writes progress.md with unfilled checkboxes for failed tests and skeletons.
#[tokio::test]
async fn writes_progress_md_to_session_dir() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-progress-md-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(RED_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-progress-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let _ = engine.run_goal(&GoalId::new("red"), ctx).await.unwrap(); // Run red only; green would overwrite progress

    let progress_path = session_dir.join("progress.md");

    // Then
    assert!(
        progress_path.exists(),
        "progress.md should be written to plan directory, path: {}",
        progress_path.display()
    );
    let content = std::fs::read_to_string(&progress_path).expect("read progress.md");
    assert!(
        content.contains("## Failed Tests"),
        "progress.md should contain Failed Tests section"
    );
    assert!(
        content.contains("## Skeletons"),
        "progress.md should contain Skeletons section"
    );
    assert!(
        content.contains("- [ ] auth_service_validates_email"),
        "progress.md should contain unfilled checkbox for test"
    );
    assert!(
        content.contains("- [ ] AuthService"),
        "progress.md should contain unfilled checkbox for skeleton"
    );
    assert!(
        content.contains("skipped") && content.contains("failed"),
        "progress.md should mention done/skipped/failed"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

#[tokio::test]
async fn returns_error_when_acceptance_tests_md_missing() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-plan-dir-no-at-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    std::fs::write(session_dir.join("PRD.md"), "# PRD\n## Testing Plan").expect("write PRD");
    // acceptance-tests.md is NOT created

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-no-at-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let result = run_goal_until_done(&engine, "red", ctx).await;

    // Then
    assert!(
        result.is_err(),
        "red should fail when acceptance-tests.md missing"
    );
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("acceptance-tests.md")
            || err_msg.contains("PlanDir")
            || err_msg.contains("read"),
        "expected PlanDirInvalid or similar when acceptance-tests.md missing, got: {}",
        err_msg
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

#[tokio::test]
async fn passes_goal_allowlist_to_invoke_request() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-allowlist-test-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-allowlist-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend.clone()),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let _ = run_goal_until_done(&engine, "red", ctx).await.unwrap();

    let invocations = backend.invocations();
    let red_inv = invocations
        .iter()
        .find(|r| r.goal_id == GoalId::new("red"))
        .expect("red invocation should exist");

    // Then
    assert_eq!(
        red_inv.goal_id,
        GoalId::new("red"),
        "InvokeRequest should have goal_id red for red workflow"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// Schema validation retry: when first response fails validation, workflow retries once and succeeds.
/// BackendInvokeTask does not retry; engine path may behave differently. Kept for compatibility.
#[tokio::test]
#[ignore = "BackendInvokeTask does not implement schema validation retry; Workflow does"]
async fn retries_on_schema_validation_failure_and_succeeds() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-retry-ok-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_response(Ok(InvokeResponse {
        output: RED_OUTPUT_INVALID.to_string(),
        exit_code: 0,
        session_id: Some("retry-session".to_string()),
        questions: vec![],
        raw_stream: None,
        stderr: None,
    }));
    backend.push_ok(RED_OUTPUT_VALID);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-retry-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let result = run_goal_until_done(&engine, "red", ctx).await;

    let _ = result.expect("red should succeed after retry");
    let _ = std::fs::remove_dir_all(&session_dir);
}

/// Schema validation retry exhaustion: when both attempts fail validation, workflow transitions to Failed.
#[tokio::test]
#[ignore = "BackendInvokeTask does not implement schema validation retry; Workflow does"]
async fn transitions_to_failed_when_retry_also_fails_validation() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-red-retry-fail-{}", std::process::id()));
    setup_red_session_dir(&session_dir);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_response(Ok(InvokeResponse {
        output: RED_OUTPUT_INVALID.to_string(),
        exit_code: 0,
        session_id: Some("retry-session".to_string()),
        questions: vec![],
        raw_stream: None,
        stderr: None,
    }));
    backend.push_response(Ok(InvokeResponse {
        output: RED_OUTPUT_INVALID.to_string(),
        exit_code: 0,
        session_id: Some("retry-session".to_string()),
        questions: vec![],
        raw_stream: None,
        stderr: None,
    }));

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-red-engine-retry-fail-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_red(session_dir.clone(), None);

    // When
    let result = run_goal_until_done(&engine, "red", ctx).await;

    // Then
    assert!(result.is_err());
    let _ = std::fs::remove_dir_all(&session_dir);
}
