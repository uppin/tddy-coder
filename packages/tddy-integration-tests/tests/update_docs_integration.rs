//! Integration tests for the update-docs goal.
//!
//! Mirrors refactor_integration.rs pattern.

mod common;

use std::sync::Arc;
use tddy_core::changeset::read_changeset_on;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{CodingBackend, GoalId, MockBackend, SharedBackend, WorkflowEngine};

use common::{ctx_update_docs, run_goal_until_done, write_changeset_with_state};

/// Minimal update-docs output as JSON (tddy-tools submit format).
const UPDATE_DOCS_OUTPUT: &str =
    r#"{"goal":"update-docs","summary":"Updated 3 documentation files.","docs_updated":3}"#;

fn write_minimal_artifacts(session_dir: &std::path::Path) {
    std::fs::write(
        session_dir.join("PRD.md"),
        "# PRD\n\nStub PRD for update-docs test.\n",
    )
    .expect("write PRD.md");
}

/// update-docs() invokes backend with goal_id "update-docs".
#[tokio::test]
async fn update_docs_invokes_backend_with_update_docs_goal() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-update-docs-goal-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    write_minimal_artifacts(&session_dir);
    write_changeset_with_state(&session_dir, "RefactorComplete", "sess-update-docs-goal");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-update-docs-goal-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend.clone()),
        storage_dir,
        Some(common::tdd_recipe().create_hooks(None)),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    let ctx = ctx_update_docs(session_dir.clone());

    // When
    let result = run_goal_until_done(&engine, "update-docs", ctx).await;

    // Then
    assert!(
        result.is_ok(),
        "update-docs should succeed, got: {:?}",
        result
    );

    let invocations = backend.invocations();
    assert!(!invocations.is_empty(), "backend should have been invoked");
    let req = invocations.last().unwrap();
    assert_eq!(
        req.goal_id,
        GoalId::new("update-docs"),
        "InvokeRequest must have goal_id update-docs"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// update-docs() transitions workflow to DocsUpdated state on success.
#[tokio::test]
async fn update_docs_transitions_to_docs_updated() {
    // Given
    let session_dir = std::env::temp_dir().join(format!(
        "tddy-update-docs-state-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    write_minimal_artifacts(&session_dir);
    write_changeset_with_state(&session_dir, "RefactorComplete", "sess-refactor-1");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-update-docs-state-engine-{}",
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

    let ctx = ctx_update_docs(session_dir.clone());

    // When
    let _ = run_goal_until_done(&engine, "update-docs", ctx)
        .await
        .unwrap();

    let changeset = read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset");

    // Then
    assert_eq!(
        changeset.state.current,
        WorkflowState::new("DocsUpdated"),
        "workflow should transition to DocsUpdated, got {}",
        changeset.state.current
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// update-docs() parses structured response with summary and docs_updated.
#[tokio::test]
async fn update_docs_parses_structured_response() {
    // Given
    let session_dir = std::env::temp_dir().join(format!(
        "tddy-update-docs-parse-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    write_minimal_artifacts(&session_dir);
    write_changeset_with_state(&session_dir, "RefactorComplete", "sess-update-docs-parse");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-update-docs-parse-engine-{}",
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

    let ctx = ctx_update_docs(session_dir.clone());

    // When
    let result = run_goal_until_done(&engine, "update-docs", ctx)
        .await
        .unwrap();

    let session = engine
        .get_session(&result.session_id)
        .await
        .unwrap()
        .unwrap();
    let output_str: String = session.context.get_sync("output").unwrap();
    let output =
        tddy_workflow_recipes::parse_update_docs_response(&output_str).expect("parse output");

    // Then
    assert!(!output.summary.is_empty(), "summary must not be empty");
    assert_eq!(output.docs_updated, 3, "docs_updated should be 3");

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// The cursor spec backend must accept update-docs goal (same `agent` invocation path as other
/// goals). A missing binary is now refused when the backend is built, so the goal is accepted over
/// a stub that answers.
#[tokio::test]
async fn cursor_backend_accepts_update_docs() {
    // Given
    let (backend, dir) = common::a_spec_backend(
        "cursor",
        r##"printf '%s\n' '{"type":"result","result":"ok","session_id":"s1"}'"##,
    );
    let req = common::in_spec_workspace(
        &dir,
        common::stub_invoke_request("update-docs", "update-docs"),
    );

    // When
    let result = backend.invoke(req).await;

    // Then
    assert!(
        result.is_ok(),
        "Cursor must accept the update-docs goal, got: {:?}",
        result
    );
}
