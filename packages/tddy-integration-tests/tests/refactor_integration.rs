//! Integration tests for the new refactor goal.
//!
//! Migrated from Workflow to WorkflowEngine.

mod common;

use std::sync::Arc;
use tddy_core::changeset::read_changeset_on;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{CodingBackend, GoalId, MockBackend, SharedBackend, WorkflowEngine};

use common::{
    ctx_refactor, run_goal_until_done, write_changeset_with_state, write_refactoring_plan,
};

/// Minimal refactor output as JSON (tddy-tools submit format).
const REFACTOR_OUTPUT: &str = r#"{"goal":"refactor","summary":"Executed 5 refactoring tasks. All tests passing after each change.","tasks_completed":5,"tests_passing":true}"#;

const UPDATE_DOCS_OUTPUT: &str =
    r#"{"goal":"update-docs","summary":"Updated 2 docs.","docs_updated":2}"#;

/// refactor() invokes backend with goal_id "refactor".
#[tokio::test]
async fn refactor_invokes_backend_with_refactor_goal() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-refactor-goal-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    write_refactoring_plan(&session_dir);
    write_changeset_with_state(&session_dir, "ValidateComplete", "sess-refactor-goal");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(REFACTOR_OUTPUT);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-refactor-goal-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend.clone()),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_refactor(session_dir.clone());

    // When
    let result = run_goal_until_done(&engine, "refactor", ctx).await;

    // Then
    assert!(result.is_ok(), "refactor should succeed, got: {:?}", result);

    let invocations = backend.invocations();
    assert!(!invocations.is_empty(), "backend should have been invoked");
    let req = invocations
        .iter()
        .find(|r| r.goal_id == GoalId::new("refactor"))
        .expect("refactor invocation should exist");
    assert_eq!(
        req.goal_id,
        GoalId::new("refactor"),
        "InvokeRequest must have goal_id refactor"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// refactor() requires refactoring-plan.md in session_dir.
#[tokio::test]
async fn refactor_requires_refactoring_plan() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-refactor-no-plan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    // Deliberately do NOT write refactoring-plan.md

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(REFACTOR_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-refactor-no-plan-engine-{}",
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

    let ctx = ctx_refactor(session_dir.clone());

    // When
    let result = run_goal_until_done(&engine, "refactor", ctx).await;

    // Then
    assert!(
        result.is_err(),
        "refactor should fail when refactoring-plan.md is missing"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// refactor() transitions workflow to RefactorComplete state on success.
#[tokio::test]
async fn refactor_transitions_to_refactor_complete() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-refactor-state-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    write_refactoring_plan(&session_dir);
    write_changeset_with_state(&session_dir, "ValidateComplete", "sess-validate-1");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(REFACTOR_OUTPUT);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-refactor-state-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_refactor(session_dir.clone());

    // When
    let _ = run_goal_until_done(&engine, "refactor", ctx).await.unwrap();

    let changeset = read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset");

    // Then
    assert_eq!(
        changeset.state.current,
        WorkflowState::new("DocsUpdated"),
        "workflow should transition to DocsUpdated (refactor -> update-docs), got {}",
        changeset.state.current
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// refactor() parses structured response with summary, tasks_completed, tests_passing.
#[tokio::test]
async fn refactor_parses_structured_response() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-refactor-parse-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    write_refactoring_plan(&session_dir);
    write_changeset_with_state(&session_dir, "ValidateComplete", "sess-refactor-parse");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(REFACTOR_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-refactor-parse-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_refactor(session_dir.clone());
    let result = engine
        .run_goal(&GoalId::new("refactor"), ctx)
        .await
        .unwrap();

    let session = engine
        .get_session(&result.session_id)
        .await
        .unwrap()
        .unwrap();
    let output_str: String = session.context.get_sync("output").unwrap();

    // When
    let output = tddy_workflow_recipes::parse_refactor_response(&output_str).expect("parse output");

    // Then
    assert!(!output.summary.is_empty(), "summary must not be empty");
    assert_eq!(output.tasks_completed, 5, "tasks_completed should be 5");
    assert!(output.tests_passing, "tests_passing should be true");

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// The cursor spec backend must not return the legacy "refactor is not supported on the Cursor
/// backend" error; Refactor uses the same invocation path as other goals (Claude parity). A missing
/// binary is now refused when the backend is built, so the goal is accepted over a stub that answers.
#[tokio::test]
async fn refactor_cursor_backend_does_not_reject_goal_before_spawn() {
    // Given
    let (backend, dir) = common::a_spec_backend("cursor", STUB_ANSWER);
    let req = common::in_spec_workspace(&dir, common::stub_invoke_request("refactor", "refactor"));

    // When
    let result = backend.invoke(req).await;

    // Then
    assert!(
        result.is_ok(),
        "Refactor on Cursor must be implemented like Claude; got {:?}",
        result
    );
}

/// What a stub `agent` prints for any goal.
const STUB_ANSWER: &str = r##"printf '%s\n' '{"type":"result","result":"ok","session_id":"s1"}'"##;
