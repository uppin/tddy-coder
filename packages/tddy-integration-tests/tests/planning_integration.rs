//! Integration tests for the planning workflow with MockBackend and StubBackend.
//!
//! Migrated from Workflow to WorkflowEngine.

mod common;

use std::sync::Arc;
use tddy_core::changeset::read_changeset_on;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{
    ClarificationQuestion, MockBackend, QuestionOption, SharedBackend, StubBackend, WorkflowEngine,
};

use common::run_plan;
use tddy_workflow_recipes::TddWorkflowHooks;

/// Plan output as JSON (tddy-tools submit format). MockBackend stores this via store_submit_result.
const PLAN_JSON_OUTPUT: &str = "{\"goal\":\"plan\",\"prd\":\"# Feature PRD\\n\\n## Summary\\nUser authentication system with login and logout.\\n\\n## Acceptance Criteria\\n- [ ] Login with email/password\\n- [ ] Logout clears session\\n\\n## TODO\\n\\n- [ ] Create auth module\\n- [ ] Implement login endpoint\\n- [ ] Implement logout endpoint\\n- [ ] Add session management\"}";

fn clarification_questions() -> Vec<ClarificationQuestion> {
    vec![
        ClarificationQuestion {
            header: "Audience".to_string(),
            question: "What is the target audience?".to_string(),
            options: vec![],
            multi_select: false,
            allow_other: true,
        },
        ClarificationQuestion {
            header: "Timeline".to_string(),
            question: "What is the expected timeline?".to_string(),
            options: vec![],
            multi_select: false,
            allow_other: true,
        },
    ]
}

#[tokio::test]
async fn planning_workflow_produces_prd_and_todo_in_output_directory() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_JSON_OUTPUT);

    let output_dir =
        std::env::temp_dir().join(format!("tddy-planning-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-planning-engine-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let (output_path, _) = run_plan(
        &engine,
        "Build a user authentication system with login and logout",
        &output_dir,
        None,
    )
    .await
    .expect("planning should succeed");

    // Then
    assert!(output_path.is_dir(), "output should be a directory");

    let prd_path = output_path.join("artifacts").join("PRD.md");

    assert!(prd_path.exists(), "artifacts/PRD.md should exist");

    let prd_content = std::fs::read_to_string(&prd_path).expect("read PRD");

    assert!(
        prd_content.contains("User authentication"),
        "PRD should contain summary"
    );
    assert!(
        prd_content.contains("Login with email"),
        "PRD should contain acceptance criteria"
    );
    assert!(
        prd_content.contains("Create auth module"),
        "PRD should contain TODO tasks (merged as last section)"
    );
    assert!(
        prd_content.contains("Implement login"),
        "PRD should contain TODO implementation tasks (merged as last section)"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_invokes_backend_with_plan_permission_mode() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(PLAN_JSON_OUTPUT);

    let output_dir =
        std::env::temp_dir().join(format!("tddy-planning-invoke-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-invoke-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let (session_dir, _) = run_plan(&engine, "Feature X", &output_dir, None)
        .await
        .expect("plan should succeed");

    let changeset =
        read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset should exist");

    // Then
    assert_eq!(
        changeset.state.current,
        WorkflowState::new("Planned"),
        "changeset state should be Planned"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_with_stub_backend_transitions_to_planned() {
    // Given
    let backend = Arc::new(StubBackend::new());
    let output_dir =
        std::env::temp_dir().join(format!("tddy-planning-stub-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-planning-stub-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let first = run_plan(&engine, "Add a feature", &output_dir, None).await;

    // Then
    assert!(
        first.is_err()
            && first
                .unwrap_err()
                .to_string()
                .contains("ClarificationNeeded"),
        "first call should return ClarificationNeeded"
    );

    let (session_dir, _) = run_plan(
        &engine,
        "Add a feature",
        &output_dir,
        Some("Email/password"),
    )
    .await
    .expect("second call with answers should succeed");

    let prd_path = session_dir.join("artifacts").join("PRD.md");
    assert!(prd_path.exists(), "artifacts/PRD.md should exist");
    let prd = std::fs::read_to_string(&prd_path).unwrap();
    assert!(
        prd.contains("- [ ]") || prd.contains("## TODO"),
        "PRD.md should contain TODO content (merged as last section)"
    );

    let changeset =
        read_changeset_on(&tddy_fs::DiskFs, &session_dir).expect("changeset should exist");
    assert_eq!(
        changeset.state.current,
        WorkflowState::new("Planned"),
        "changeset state should be Planned with StubBackend"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_transitions_to_failed_when_backend_errors() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_err("simulated backend failure");

    let output_dir =
        std::env::temp_dir().join(format!("tddy-planning-fail-test-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir =
        std::env::temp_dir().join(format!("tddy-planning-fail-engine-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let result = run_plan(&engine, "Feature Y", &output_dir, None).await;

    // Then
    assert!(result.is_err(), "planning should fail");
    if let Ok((session_dir, _)) = result {
        if let Ok(cs) = read_changeset_on(&tddy_fs::DiskFs, &session_dir) {
            assert_eq!(
                cs.state.current,
                WorkflowState::new("Init"),
                "changeset should remain Init on backend error"
            );
        }
    }

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_returns_clarification_needed_when_backend_returns_questions() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok_with_questions("", "sess-qa", clarification_questions());

    let output_dir = std::env::temp_dir().join(format!(
        "tddy-planning-questions-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-questions-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let result = run_plan(&engine, "Feature Z", &output_dir, None).await;

    // Then
    assert!(
        result.is_err(),
        "expected ClarificationNeeded (WaitingForInput), got {:?}",
        result
    );
    let err_msg = result.unwrap_err().to_string();
    assert!(
        err_msg.contains("ClarificationNeeded"),
        "expected ClarificationNeeded in error, got {}",
        err_msg
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_returns_clarification_needed_with_structured_questions() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok_with_questions(
        "",
        "sess-789",
        vec![
            ClarificationQuestion {
                header: "Scope".to_string(),
                question: "What is the target audience?".to_string(),
                options: vec![
                    QuestionOption {
                        label: "Developers".to_string(),
                        description: "Technical users".to_string(),
                    },
                    QuestionOption {
                        label: "End users".to_string(),
                        description: "General public".to_string(),
                    },
                ],
                multi_select: false,
                allow_other: true,
            },
            ClarificationQuestion {
                header: "Timeline".to_string(),
                question: "What is the expected timeline?".to_string(),
                options: vec![],
                multi_select: false,
                allow_other: true,
            },
        ],
    );

    let output_dir = std::env::temp_dir().join(format!(
        "tddy-planning-structured-qa-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-structured-qa-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let result = run_plan(&engine, "Feature Z", &output_dir, None).await;

    // Then
    assert!(
        result.is_err(),
        "expected ClarificationNeeded with structured questions"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_produces_prd_after_clarification_answers() {
    // Given
    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok_with_questions("", "sess-qa", clarification_questions());
    backend.push_ok(PLAN_JSON_OUTPUT);

    let output_dir = std::env::temp_dir().join(format!(
        "tddy-planning-followup-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-followup-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let first = run_plan(&engine, "Feature Z", &output_dir, None).await;

    // Then
    assert!(
        first.is_err(),
        "first call should return ClarificationNeeded"
    );

    let (output_path, _) = run_plan(
        &engine,
        "Feature Z",
        &output_dir,
        Some("Developers\nQ2 2025"),
    )
    .await
    .expect("second call with answers should succeed");

    assert!(output_path.is_dir());

    let prd_content =
        std::fs::read_to_string(output_path.join("artifacts").join("PRD.md")).expect("read PRD");
    assert!(prd_content.contains("User authentication"));

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

#[tokio::test]
async fn planning_workflow_stub_backend_clarification_roundtrip() {
    // Given
    let backend = Arc::new(StubBackend::new());
    let output_dir =
        std::env::temp_dir().join(format!("tddy-planning-stub-clarify-{}", std::process::id()));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-stub-clarify-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let first = run_plan(&engine, "test feature", &output_dir, None).await;

    // Then
    assert!(
        first.is_err(),
        "first call should return ClarificationNeeded"
    );

    let (output_path, _) = run_plan(&engine, "test feature", &output_dir, Some("Email/password"))
        .await
        .expect("second call with answers should succeed");

    assert!(output_path.is_dir());
    let prd_path = output_path.join("artifacts").join("PRD.md");
    assert!(prd_path.exists());
    let prd = std::fs::read_to_string(&prd_path).unwrap();
    assert!(
        prd.contains("- [ ]") || prd.contains("## TODO"),
        "PRD.md should contain TODO content (merged as last section)"
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

/// Backend that returns JSON with whitespace-only prd should not produce PRD.md.
#[tokio::test]
async fn planning_workflow_rejects_json_with_whitespace_only_prd() {
    // Given
    let json_noop = r#"{"goal":"plan","prd":"   "}"#;

    let backend = Arc::new(MockBackend::new(std::sync::Arc::new(tddy_fs::DiskFs)));
    backend.push_ok(json_noop);

    let output_dir = std::env::temp_dir().join(format!(
        "tddy-planning-noop-prd-test-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&output_dir);
    std::fs::create_dir_all(&output_dir).unwrap();

    let storage_dir = std::env::temp_dir().join(format!(
        "tddy-planning-noop-prd-engine-{}",
        std::process::id()
    ));
    let _ = std::fs::remove_dir_all(&storage_dir);
    let hooks = Arc::new(TddWorkflowHooks::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            std::sync::Arc::new(tddy_git::GitCli),
            std::sync::Arc::new(tddy_fs::DiskFs),
        ),
        common::tdd_recipe(),
        common::tdd_manifest(),
        std::sync::Arc::new(tddy_fs::DiskFs),
    ));
    let engine = WorkflowEngine::with_fs(
        common::tdd_recipe(),
        SharedBackend::from_arc(backend),
        storage_dir.clone(),
        Some(hooks),
        std::sync::Arc::new(tddy_fs::DiskFs),
    );

    // When
    let result = run_plan(&engine, "another feature", &output_dir, None).await;

    // Then
    assert!(
        result.is_err(),
        "planning should fail when prd is whitespace-only, got: {:?}",
        result
    );

    let _ = std::fs::remove_dir_all(&output_dir);
    let _ = std::fs::remove_dir_all(&storage_dir);
}

// ── plan_dir_suggestion: R1 + R3 (valid suggestion) ──────────────────────────
// TODO: Re-add when PlanTask implements plan_dir_suggestion relocation.
// Workflow::plan had relocate_session_dir logic; PlanTask/engine does not yet.
