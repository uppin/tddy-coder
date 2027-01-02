//! Integration tests for the full workflow (plan -> acceptance-tests -> red -> green).
//!
//! These acceptance tests define the expected behavior when running the full workflow
//! without a specific --goal. They verify chaining, resume logic, and next_goal_for_state.
//!
//! Migrated from Workflow to WorkflowEngine.

mod common;

use common::{
    ctx_acceptance_tests, ctx_green, ctx_plan, ctx_red, run_goal_until_done, run_plan,
    session_dir_for_new_session, temp_dir_with_git_repo, write_changeset_with_state,
};
use rstest::rstest;
use std::sync::Arc;
use tddy_core::changeset::{read_changeset_on, write_changeset_on, Changeset};
use tddy_core::workflow::graph::ExecutionStatus;
use tddy_core::workflow::hooks::RunnerHooks;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{GoalId, MockBackend, SharedBackend, StubBackend};
use tddy_workflow_recipes::TddWorkflowHooks;

const PLAN_OUTPUT: &str = r##"{"goal":"plan","prd":"# Feature PRD\n\n## Summary\nUser authentication system with login and logout.\n\n## Testing Plan\n\n### Test Level\nIntegration - changes how auth component interacts with session storage.\n\n### Acceptance Tests\n- [ ] **Integration**: Login stores session token (packages/auth/tests/session.it.rs)\n- [ ] **Integration**: Logout clears session (packages/auth/tests/session.it.rs)\n\n## TODO\n\n- [ ] Create auth module\n- [ ] Implement login endpoint","branch_suggestion":"feature/auth","worktree_suggestion":"feature-auth"}"##;

const ACCEPTANCE_TESTS_OUTPUT: &str = r#"{"goal":"acceptance-tests","summary":"Created 2 acceptance tests. All failing (Red state) as expected.","tests":[{"name":"login_stores_session_token","file":"packages/auth/tests/session.it.rs","line":15,"status":"failing"},{"name":"logout_clears_session","file":"packages/auth/tests/session.it.rs","line":28,"status":"failing"}]}"#;

const RED_OUTPUT: &str = r#"{"goal":"red","summary":"Created 2 skeleton methods and 3 failing unit tests. All tests failing as expected.","tests":[{"name":"auth_service_validates_email","file":"packages/auth/src/service.rs","line":42,"status":"failing"},{"name":"auth_service_rejects_empty_email","file":"packages/auth/src/service.rs","line":55,"status":"failing"},{"name":"session_store_persists_token","file":"packages/auth/tests/session_it.rs","line":22,"status":"failing"}],"skeletons":[{"name":"AuthService","file":"packages/auth/src/service.rs","line":10,"kind":"struct"},{"name":"validate_email","file":"packages/auth/src/service.rs","line":25,"kind":"method"}]}"#;

const GREEN_OUTPUT_ALL_PASS: &str = r#"{"goal":"green","summary":"Implemented 2 methods. All 3 unit tests and 2 acceptance tests passing.","tests":[{"name":"auth_service_validates_email","file":"packages/auth/src/service.rs","line":42,"status":"passing"},{"name":"auth_service_rejects_empty_email","file":"packages/auth/src/service.rs","line":55,"status":"passing"},{"name":"session_store_persists_token","file":"packages/auth/tests/session_it.rs","line":22,"status":"passing"}],"implementations":[{"name":"AuthService","file":"packages/auth/src/service.rs","line":10,"kind":"struct"},{"name":"validate_email","file":"packages/auth/src/service.rs","line":25,"kind":"method"}],"test_command":"cargo test","prerequisite_actions":"None","run_single_or_selected_tests":"cargo test <name>"}"#;

const EVALUATE_OUTPUT_CHAIN: &str = r#"{"goal":"evaluate-changes","summary":"Evaluated. All criteria met.","risk_level":"low","build_results":[{"package":"tddy-core","status":"pass","notes":null}],"issues":[],"changeset_sync":{"status":"synced","items_updated":0,"items_added":0},"files_analyzed":[],"test_impact":{"tests_affected":0,"new_tests_needed":0},"changed_files":[],"affected_tests":[],"validity_assessment":"OK"}"#;

/// Full workflow chains plan -> acceptance-tests -> red -> green on a single WorkflowEngine.
/// Uses run_workflow_from so the graph chains all steps in one run.
/// Now expects ElicitationNeeded after plan, then resume completes the rest.
#[tokio::test]
async fn full_workflow_chains_all_steps() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("full-workflow-chain");
    let init_cs = Changeset {
        initial_prompt: Some("Build auth".to_string()),
        ..Changeset::default()
    };
    let _ = write_changeset_on(&tddy_fs::DiskFs, &session_dir, &init_cs);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(EVALUATE_OUTPUT_CHAIN);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-full-chain-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let ctx = ctx_plan(
        "Build auth",
        output_dir.clone(),
        session_dir.clone(),
        None,
        None,
    );
    let plan_gid = GoalId::new("plan");
    let result = engine.run_workflow_from(&plan_gid, ctx).await.unwrap();

    // Then
    assert!(
        matches!(result.status, ExecutionStatus::ElicitationNeeded { .. }),
        "plan should trigger ElicitationNeeded, got {:?}",
        result.status
    );

    let mut result = engine.run_session(&result.session_id).await.unwrap();
    loop {
        match &result.status {
            ExecutionStatus::Completed => break,
            ExecutionStatus::Paused { .. } => {
                result = engine.run_session(&result.session_id).await.unwrap();
            }
            other => panic!("unexpected status: {:?}", other),
        }
    }

    let inv_count = backend.invocations().len();
    assert_eq!(
        inv_count, 8,
        "plan+at+red+green+evaluate+validate+refactor+update-docs (no demo), got {}",
        inv_count
    );
    let changeset = read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset");
    assert_eq!(changeset.state.current, WorkflowState::new("DocsUpdated"));

    let _ = std::fs::remove_dir_all(&output_dir);
}

/// Full workflow with StubBackend reaches GreenComplete (tddy-demo flow).
/// StubBackend always asks clarification (plan) and permission (acceptance-tests).
#[tokio::test]
async fn full_workflow_with_stub_backend_reaches_green_complete() {
    // Given
    let (output_dir, _) = temp_dir_with_git_repo("full-workflow-stub");

    let backend = Arc::new(StubBackend::new());
    let storage_dir =
        std::env::temp_dir().join(format!("tddy-full-stub-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let first = run_plan(&engine, "Add a feature", &output_dir, None).await;

    // Then
    assert!(
        first.is_err(),
        "plan should ask clarification first (StubBackend)"
    );

    let (session_dir, _) = run_plan(
        &engine,
        "Add a feature",
        &output_dir,
        Some("Email/password"),
    )
    .await
    .expect("plan should succeed with clarification answer");

    let ctx = ctx_acceptance_tests(session_dir.clone(), Some(output_dir.clone()), None, false);
    let at_gid = GoalId::new("acceptance-tests");
    let result = engine.run_goal(&at_gid, ctx).await.unwrap();
    assert!(
        matches!(result.status, ExecutionStatus::WaitingForInput { .. }),
        "acceptance-tests should ask permission first"
    );

    let ctx = ctx_acceptance_tests(
        session_dir.clone(),
        Some(output_dir.clone()),
        Some("Yes"),
        false,
    );
    let result = run_goal_until_done(&engine, "acceptance-tests", ctx)
        .await
        .unwrap();
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    let ctx = ctx_red(session_dir.clone(), None);
    let result = run_goal_until_done(&engine, "red", ctx).await.unwrap();
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    let ctx = ctx_green(session_dir.clone(), None, false);
    let result = run_goal_until_done(&engine, "green", ctx).await.unwrap();
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    let changeset = read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset");
    assert!(
        matches!(
            changeset.state.current.as_str(),
            "GreenComplete" | "Evaluated" | "ValidateComplete" | "RefactorComplete" | "DocsUpdated"
        ),
        "StubBackend chain should reach GreenComplete or beyond, got {}",
        changeset.state.current
    );

    let _ = std::fs::remove_dir_all(&output_dir);
}

/// next_goal_for_state maps each workflow state to the next goal.
#[rstest]
#[case::init("Init", Some("interview"))]
#[case::interview("Interview", Some("interview"))]
#[case::planned("Planned", Some("acceptance-tests"))]
#[case::acceptance_tests_ready("AcceptanceTestsReady", Some("red"))]
#[case::red_tests_ready("RedTestsReady", Some("green"))]
#[case::green_complete("GreenComplete", Some("demo"))]
#[case::failed("Failed", None)]
#[case::unknown("Unknown", Some("interview"))]
fn next_goal_for_state_maps_states_correctly(
    #[case] state: &str,
    #[case] expected_goal: Option<&str>,
) {
    let r = common::tdd_recipe();
    assert_eq!(
        r.next_goal_for_state(&WorkflowState::new(state)),
        expected_goal.map(GoalId::new)
    );
}

/// Resume from Planned: skip plan, run acceptance-tests -> red -> green -> evaluate -> validate -> refactor.
#[tokio::test]
async fn full_workflow_resume_from_planned() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("full-resume-planned");
    std::fs::write(
        session_dir.join("PRD.md"),
        "# PRD\n## Testing Plan\n\n## TODO\n\n- [ ] Task 1",
    )
    .expect("write PRD");
    write_changeset_with_state(&session_dir, "Planned", "sess-resume-planned");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(EVALUATE_OUTPUT_CHAIN);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-resume-planned-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let ctx = ctx_acceptance_tests(session_dir.clone(), Some(output_dir), None, false);
    let result = run_goal_until_done(&engine, "acceptance-tests", ctx)
        .await
        .unwrap();

    // Then
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    assert_eq!(
        backend.invocations().len(),
        7,
        "plan skipped; at, red, green, evaluate, validate, refactor, update-docs"
    );

    let _ = std::fs::remove_dir_all(session_dir.parent().unwrap());
}

/// Resume from AcceptanceTestsReady: skip plan and acceptance-tests, run red -> green -> evaluate -> validate -> refactor -> update-docs.
#[tokio::test]
async fn full_workflow_resume_from_acceptance_tests_ready() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-full-resume-at-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    std::fs::write(session_dir.join("PRD.md"), "# PRD\n## Testing Plan").expect("write PRD");
    std::fs::write(
        session_dir.join("acceptance-tests.md"),
        "# Acceptance Tests\n## Tests\n- login_stores_session_token",
    )
    .expect("write acceptance-tests.md");
    write_changeset_with_state(&session_dir, "AcceptanceTestsReady", "sess-resume-at");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(EVALUATE_OUTPUT_CHAIN);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-resume-at-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let ctx = ctx_red(session_dir.clone(), None);
    let result = run_goal_until_done(&engine, "red", ctx).await.unwrap();

    // Then
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    assert_eq!(
        backend.invocations().len(),
        6,
        "plan and at skipped; red, green, evaluate, validate, refactor, update-docs"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// When state is GreenComplete, next_goal_for_state returns "demo" (then evaluate).
#[test]
fn full_workflow_resume_from_green_complete_returns_demo() {
    // Given / When / Then
    assert_eq!(
        common::tdd_recipe().next_goal_for_state(&WorkflowState::new("GreenComplete")),
        Some(GoalId::new("demo"))
    );
}

// ── Acceptance tests for TDD Workflow Restructure PRD ─────────────────────────

const EVALUATE_OUTPUT: &str = r#"{"goal":"evaluate-changes","summary":"Evaluated 3 changed files. All criteria met.","risk_level":"low","build_results":[{"package":"tddy-core","status":"pass","notes":null}],"issues":[],"changeset_sync":{"status":"synced","items_updated":0,"items_added":0},"files_analyzed":[{"file":"src/workflow/mod.rs","lines_changed":50,"changeset_item":null}],"test_impact":{"tests_affected":5,"new_tests_needed":0},"changed_files":[{"path":"src/workflow/mod.rs","change_type":"modified","lines_added":30,"lines_removed":10}],"affected_tests":[{"path":"tests/full_workflow_integration.rs","status":"updated","description":"Updated for new demo/evaluate flow"}],"validity_assessment":"All acceptance criteria from the PRD are addressed."}"#;

const DEMO_OUTPUT: &str = r#"{"goal":"demo","summary":"Demo ran successfully. CLI produced expected output.","demo_type":"cli","steps_completed":2,"verification":"CLI runs without error"}"#;

/// AC1, AC7: Full workflow chains plan → acceptance-tests → red → green → demo → evaluate → validate → refactor
#[tokio::test]
async fn full_workflow_includes_demo_and_evaluate() {
    // Given
    let (output_dir, _) = temp_dir_with_git_repo("full-wf-demo-evaluate");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(DEMO_OUTPUT);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-full-demo-eval-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let (session_dir, _) = run_plan(&engine, "Build auth", &output_dir, None)
        .await
        .expect("plan should succeed");

    std::fs::write(
        session_dir.join("demo-plan.md"),
        "# Demo\n## Steps\n- Run CLI\n## Verification\nCLI runs.",
    )
    .expect("write demo-plan.md");

    let ctx = ctx_acceptance_tests(session_dir.clone(), Some(output_dir.clone()), None, true);
    let result = run_goal_until_done(&engine, "acceptance-tests", ctx)
        .await
        .unwrap();

    // Then
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    assert_eq!(
        read_changeset_on(&tddy_fs::DiskFs, &session_dir)
            .unwrap()
            .state
            .current,
        WorkflowState::new("DocsUpdated")
    );
    assert_eq!(backend.invocations().len(), 9);

    let _ = std::fs::remove_dir_all(&output_dir);
}

/// AC2, AC3: Full workflow where demo is skipped proceeds green → evaluate → validate → refactor → update-docs.
#[tokio::test]
async fn full_workflow_skip_demo_goes_to_evaluate() {
    // Given
    let (output_dir, _) = temp_dir_with_git_repo("full-wf-skip-demo");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-skip-demo-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let (session_dir, _) = run_plan(&engine, "Build auth", &output_dir, None)
        .await
        .expect("plan should succeed");

    let ctx = ctx_acceptance_tests(session_dir.clone(), Some(output_dir.clone()), None, false);
    let result = run_goal_until_done(&engine, "acceptance-tests", ctx)
        .await
        .unwrap();

    // Then
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    assert_eq!(
        read_changeset_on(&tddy_fs::DiskFs, &session_dir)
            .unwrap()
            .state
            .current,
        WorkflowState::new("DocsUpdated")
    );
    assert_eq!(backend.invocations().len(), 8);

    let _ = std::fs::remove_dir_all(&output_dir);
}

/// AC7, AC8, AC9: Unit test for next_goal_for_state mapping.
#[test]
fn next_goal_for_state_includes_demo_and_evaluate() {
    // Given
    let r = common::tdd_recipe();

    // Then
    assert_eq!(
        r.next_goal_for_state(&WorkflowState::new("GreenComplete")),
        Some(GoalId::new("demo"))
    );
    assert_eq!(
        r.next_goal_for_state(&WorkflowState::new("DemoComplete")),
        Some(GoalId::new("evaluate"))
    );
    assert_eq!(
        r.next_goal_for_state(&WorkflowState::new("Evaluated")),
        Some(GoalId::new("validate"))
    );
}

/// AC11: GoalOptions has no run_demo field (single options type for all goals).
#[test]
fn goal_options_no_run_demo_field() {
    // Given
    use tddy_core::GoalOptions;
    let _explicit = GoalOptions {
        model: None,
        agent_output: false,
        agent_output_sink: None,
        conversation_output_path: None,
        inherit_stdin: false,
        allowed_tools_extras: None,
        debug: false,
    };

    // When
    let options = GoalOptions::default();

    // Then
    assert!(options.model.is_none());
}

/// AC (R6): next_goal_for_state("Evaluated") returns Some("validate").
#[test]
fn next_goal_evaluated_returns_validate() {
    // Given / When / Then
    assert_eq!(
        common::tdd_recipe().next_goal_for_state(&WorkflowState::new("Evaluated")),
        Some(GoalId::new("validate"))
    );
}

/// AC (R6): next_goal_for_state("ValidateComplete") returns Some("refactor").
#[test]
fn next_goal_validate_complete_returns_refactor() {
    // Given / When / Then
    assert_eq!(
        common::tdd_recipe().next_goal_for_state(&WorkflowState::new("ValidateComplete")),
        Some(GoalId::new("refactor"))
    );
}

/// AC (R6): next_goal_for_state("RefactorComplete") returns Some("update-docs").
#[test]
fn next_goal_refactor_complete_returns_update_docs() {
    // Given / When / Then
    assert_eq!(
        common::tdd_recipe().next_goal_for_state(&WorkflowState::new("RefactorComplete")),
        Some(GoalId::new("update-docs"))
    );
}

/// next_goal_for_state("DocsUpdated") returns None (terminal).
#[test]
fn next_goal_docs_updated_returns_none() {
    // Given / When / Then
    assert_eq!(
        common::tdd_recipe().next_goal_for_state(&WorkflowState::new("DocsUpdated")),
        None
    );
}

/// AC10: plain full workflow uses a single WorkflowEngine instance.
/// With hook-triggered elicitation: plan returns ElicitationNeeded, then resume completes.
#[tokio::test]
async fn plain_full_workflow_uses_single_workflow_instance() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("single-instance-test");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(DEMO_OUTPUT);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-single-instance-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    let init_cs = Changeset {
        initial_prompt: Some("Build auth".to_string()),
        ..Changeset::default()
    };
    let _ = write_changeset_on(&tddy_fs::DiskFs, &session_dir, &init_cs);
    std::fs::write(
        session_dir.join("demo-plan.md"),
        "# Demo\n## Steps\n- Run CLI\n## Verification\nOK",
    )
    .expect("write demo-plan.md");

    // When
    let mut ctx = ctx_plan(
        "Build auth",
        output_dir.clone(),
        session_dir.clone(),
        None,
        None,
    );
    ctx.insert("run_optional_step_x".to_string(), serde_json::json!(true));
    let plan_gid = GoalId::new("plan");
    let result = engine.run_workflow_from(&plan_gid, ctx).await.unwrap();

    // Then
    assert!(
        matches!(result.status, ExecutionStatus::ElicitationNeeded { .. }),
        "plan should return ElicitationNeeded, got {:?}",
        result.status
    );

    let mut result = engine.run_session(&result.session_id).await.unwrap();
    loop {
        match &result.status {
            ExecutionStatus::Completed => break,
            ExecutionStatus::Paused { .. } => {
                result = engine.run_session(&result.session_id).await.unwrap();
            }
            other => panic!("unexpected status: {:?}", other),
        }
    }

    let invocations = backend.invocations();
    assert_eq!(invocations.len(), 9);

    let goals: Vec<_> = invocations.iter().map(|inv| inv.goal_id.as_str()).collect();
    assert_eq!(goals[0], "plan");
    assert_eq!(goals[1], "acceptance-tests");
    assert_eq!(goals[2], "red");
    assert_eq!(goals[3], "green");
    assert_eq!(goals[4], "demo");
    assert_eq!(goals[5], "evaluate");
    assert_eq!(goals[6], "validate");
    assert_eq!(goals[7], "refactor");
    assert_eq!(goals[8], "update-docs");

    let _ = std::fs::remove_dir_all(&output_dir);
}

// ── Phase 5: Full workflow chains all 8 steps ───────────────────────────────

const VALIDATE_SUBAGENTS_OUTPUT: &str = r#"{"goal":"validate","summary":"All 3 subagents completed. Reports and refactoring plan written.","tests_report_written":true,"prod_ready_report_written":true,"clean_code_report_written":true,"refactoring_plan_written":true}"#;

const REFACTOR_OUTPUT_COMPLETE: &str = r#"{"goal":"refactor","summary":"Completed 5 refactoring tasks. All tests passing.","tasks_completed":5,"tests_passing":true}"#;

const UPDATE_DOCS_OUTPUT: &str =
    r#"{"goal":"update-docs","summary":"Updated 3 docs.","docs_updated":3}"#;

/// Phase 5 / PRD R7: Full workflow chains all 9 steps (plan through update-docs).
#[tokio::test]
async fn full_workflow_chains_all_eight_steps_with_validate_and_refactor() {
    // Given
    let (output_dir, _) = temp_dir_with_git_repo("full-wf-8-steps");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(DEMO_OUTPUT);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-full-9-steps-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let (session_dir, _) = run_plan(&engine, "Build auth", &output_dir, None)
        .await
        .expect("plan should succeed");

    std::fs::write(
        session_dir.join("demo-plan.md"),
        "# Demo\n## Steps\n- Run CLI\n## Verification\nCLI runs.",
    )
    .expect("write demo-plan.md");

    let ctx = ctx_acceptance_tests(session_dir.clone(), Some(output_dir.clone()), None, true);
    let result = run_goal_until_done(&engine, "acceptance-tests", ctx)
        .await
        .unwrap();

    // Then
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    assert_eq!(
        read_changeset_on(&tddy_fs::DiskFs, &session_dir)
            .unwrap()
            .state
            .current,
        WorkflowState::new("DocsUpdated")
    );
    assert_eq!(backend.invocations().len(), 9);

    let invocations = backend.invocations();
    let goals: Vec<_> = invocations.iter().map(|inv| inv.goal_id.as_str()).collect();
    assert_eq!(goals[0], "plan");
    assert_eq!(goals[1], "acceptance-tests");
    assert_eq!(goals[2], "red");
    assert_eq!(goals[3], "green");
    assert_eq!(goals[4], "demo");
    assert_eq!(goals[5], "evaluate");
    assert_eq!(goals[6], "validate");
    assert_eq!(goals[7], "refactor");
    assert_eq!(goals[8], "update-docs");

    let _ = std::fs::remove_dir_all(&output_dir);
}

// ── Hook-Triggered Elicitation acceptance tests ──────────────────────────────

/// TddWorkflowHooks triggers DocumentApproval after plan task when PRD.md exists.
#[tokio::test]
async fn tdd_hooks_elicitation_returns_plan_approval_when_prd_exists() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-hooks-elicit-prd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    std::fs::write(session_dir.join("PRD.md"), "# Test PRD\n\nContent here.").expect("write PRD");

    let hooks = TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );
    let ctx = tddy_core::workflow::context::Context::new();
    ctx.set_sync("session_dir", session_dir.clone());

    let result = tddy_core::workflow::task::TaskResult {
        task_id: "plan".to_string(),
        response: "done".to_string(),
        next_action: tddy_core::workflow::task::NextAction::Continue,
        status_message: None,
    };

    // When
    let event = hooks.elicitation_after_task("plan", &ctx, &result);

    // Then
    assert!(
        event.is_some(),
        "elicitation_after_task should return Some when PRD.md exists"
    );
    match event {
        Some(tddy_core::ElicitationEvent::DocumentApproval { content }) => {
            assert!(
                content.contains("Test PRD"),
                "content should contain PRD file contents"
            );
        }
        Some(tddy_core::ElicitationEvent::WorktreeConfirmation { .. }) => {
            panic!("expected DocumentApproval, got WorktreeConfirmation");
        }
        None => {}
    }

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// TddWorkflowHooks returns None for non-plan tasks.
#[tokio::test]
async fn tdd_hooks_elicitation_returns_none_for_non_plan_tasks() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-hooks-elicit-nonplan-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    std::fs::write(session_dir.join("PRD.md"), "# PRD").expect("write PRD");

    let hooks = TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );
    let ctx = tddy_core::workflow::context::Context::new();
    ctx.set_sync("session_dir", session_dir.clone());

    let result = tddy_core::workflow::task::TaskResult {
        task_id: "red".to_string(),
        response: "done".to_string(),
        next_action: tddy_core::workflow::task::NextAction::Continue,
        status_message: None,
    };

    // When / Then
    assert!(
        hooks.elicitation_after_task("red", &ctx, &result).is_none(),
        "elicitation_after_task should return None for non-plan tasks"
    );
    assert!(hooks
        .elicitation_after_task("acceptance-tests", &ctx, &result)
        .is_none(),);
    assert!(hooks
        .elicitation_after_task("green", &ctx, &result)
        .is_none(),);

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// TddWorkflowHooks returns None when PRD.md doesn't exist.
#[tokio::test]
async fn tdd_hooks_elicitation_returns_none_when_no_prd() {
    // Given
    let session_dir =
        std::env::temp_dir().join(format!("tddy-hooks-elicit-noprd-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&session_dir);
    std::fs::create_dir_all(&session_dir).expect("create plan dir");

    let hooks = TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );
    let ctx = tddy_core::workflow::context::Context::new();
    ctx.set_sync("session_dir", session_dir.clone());

    let result = tddy_core::workflow::task::TaskResult {
        task_id: "plan".to_string(),
        response: "done".to_string(),
        next_action: tddy_core::workflow::task::NextAction::Continue,
        status_message: None,
    };

    // When / Then
    assert!(
        hooks
            .elicitation_after_task("plan", &ctx, &result)
            .is_none(),
        "elicitation_after_task should return None when PRD.md doesn't exist"
    );

    let _ = std::fs::remove_dir_all(&session_dir);
}

/// Full workflow with TddWorkflowHooks: engine returns ElicitationNeeded after plan.
#[tokio::test]
async fn full_workflow_returns_elicitation_needed_after_plan() {
    // Given
    let output_dir =
        std::env::temp_dir().join(format!("tddy-full-wf-elicit-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).expect("create output dir");
    let session_dir = session_dir_for_new_session();
    std::fs::create_dir_all(&session_dir).expect("create plan dir");
    let init_cs = Changeset {
        initial_prompt: Some("Build auth".to_string()),
        ..Changeset::default()
    };
    let _ = write_changeset_on(&tddy_fs::DiskFs, &session_dir, &init_cs);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-full-elicit-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(SharedBackend::from_arc(backend), storage_dir.clone());

    // When
    let ctx = ctx_plan(
        "Build auth",
        output_dir.clone(),
        session_dir.clone(),
        None,
        None,
    );
    let plan_gid = GoalId::new("plan");
    let result = engine.run_workflow_from(&plan_gid, ctx).await.unwrap();

    // Then
    assert!(
        matches!(result.status, ExecutionStatus::ElicitationNeeded { .. }),
        "full workflow should return ElicitationNeeded after plan, got {:?}",
        result.status
    );

    if let ExecutionStatus::ElicitationNeeded { ref event } = result.status {
        match event {
            tddy_core::ElicitationEvent::DocumentApproval { ref content } => {
                assert!(!content.is_empty(), "content should not be empty");
            }
            tddy_core::ElicitationEvent::WorktreeConfirmation { .. } => {
                panic!("test expects DocumentApproval, not WorktreeConfirmation");
            }
        }
    }

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

/// Full workflow: after ElicitationNeeded, caller can resume and workflow continues.
#[tokio::test]
async fn full_workflow_resumes_after_elicitation_approval() {
    // Given
    let (output_dir, session_dir) = temp_dir_with_git_repo("full-wf-elicit-resume");
    let init_cs = Changeset {
        initial_prompt: Some("Build auth".to_string()),
        ..Changeset::default()
    };
    let _ = write_changeset_on(&tddy_fs::DiskFs, &session_dir, &init_cs);

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(EVALUATE_OUTPUT_CHAIN);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-full-elicit-resume-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let ctx = ctx_plan(
        "Build auth",
        output_dir.clone(),
        session_dir.clone(),
        None,
        None,
    );
    let plan_gid = GoalId::new("plan");
    let result = engine.run_workflow_from(&plan_gid, ctx).await.unwrap();
    assert!(
        matches!(result.status, ExecutionStatus::ElicitationNeeded { .. }),
        "first call should return ElicitationNeeded"
    );

    let mut result = engine.run_session(&result.session_id).await.unwrap();
    loop {
        match &result.status {
            ExecutionStatus::Completed => break,
            ExecutionStatus::ElicitationNeeded { .. } | ExecutionStatus::WaitingForInput { .. } => {
                panic!("unexpected status after resume: {:?}", result.status);
            }
            ExecutionStatus::Error(e) => panic!("unexpected error: {}", e),
            ExecutionStatus::Paused { .. } => {
                result = engine.run_session(&result.session_id).await.unwrap();
            }
        }
    }

    // Then
    assert_eq!(
        backend.invocations().len(),
        8,
        "plan+at+red+green+evaluate+validate+refactor+update-docs"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

/// Phase 5: Full workflow with skipped demo still includes validate, refactor, and update-docs.
#[tokio::test]
async fn full_workflow_skip_demo_includes_validate_and_refactor() {
    // Given
    let (output_dir, _) = temp_dir_with_git_repo("full-wf-skip-demo-8");

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_OUTPUT);
    backend.push_ok(ACCEPTANCE_TESTS_OUTPUT);
    backend.push_ok(RED_OUTPUT);
    backend.push_ok(GREEN_OUTPUT_ALL_PASS);
    backend.push_ok(EVALUATE_OUTPUT);
    backend.push_ok(VALIDATE_SUBAGENTS_OUTPUT);
    backend.push_ok(REFACTOR_OUTPUT_COMPLETE);
    backend.push_ok(UPDATE_DOCS_OUTPUT);

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-skip-demo-8-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let engine = common::tdd_engine(
        SharedBackend::from_arc(backend.clone()),
        storage_dir.clone(),
    );

    // When
    let (session_dir, _) = run_plan(&engine, "Build auth", &output_dir, None)
        .await
        .expect("plan");

    let ctx = ctx_acceptance_tests(session_dir.clone(), Some(output_dir.clone()), None, false);
    let result = run_goal_until_done(&engine, "acceptance-tests", ctx)
        .await
        .unwrap();

    // Then
    assert!(!matches!(result.status, ExecutionStatus::Error(_)));

    assert_eq!(
        read_changeset_on(&tddy_fs::DiskFs, &session_dir)
            .unwrap()
            .state
            .current,
        WorkflowState::new("DocsUpdated")
    );
    assert_eq!(backend.invocations().len(), 8);

    let _ = std::fs::remove_dir_all(&output_dir);
}
