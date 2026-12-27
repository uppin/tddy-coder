//! The whole TDD workflow of `tddy-coder`, driven by a gRPC client that starts it with a feature input.

use pretty_assertions::assert_eq;
use tddy_e2e_coder::a_coder;

/// Every state change of the stub workflow. `TddWorkflowHooks::before_task` persists the transitional state before it is
/// announced, so a client often sees an identity transition (`RedTesting` → `RedTesting`).
const TRANSITIONS: [(&str, &str); 19] = [
    ("Interviewing", "Interviewing"),
    ("Interviewing", "Interviewing"),
    ("Interviewing", "Interviewed"),
    ("Planning", "Planned"),
    ("Planning", "Planned"),
    ("AcceptanceTesting", "AcceptanceTesting"),
    ("AcceptanceTesting", "AcceptanceTestsReady"),
    ("RedTesting", "RedTesting"),
    ("RedTesting", "RedTestsReady"),
    ("GreenImplementing", "GreenImplementing"),
    ("GreenImplementing", "GreenComplete"),
    ("Evaluating", "Evaluating"),
    ("Evaluating", "Evaluated"),
    ("Validating", "Validating"),
    ("Validating", "ValidateComplete"),
    ("Refactoring", "Refactoring"),
    ("Refactoring", "RefactorComplete"),
    ("UpdatingDocs", "UpdatingDocs"),
    ("UpdatingDocs", "DocsUpdated"),
];

#[tokio::test]
async fn full_workflow_with_clarification_completes() {
    // Given
    let coder = a_coder().recipe("tdd").start().await;
    let mut remote = coder.remote_over_grpc().await;

    // When
    remote.submit_feature("Build auth").await;
    let run = remote.answer_first_options_until_complete().await;

    // Then — it succeeds, and the client may give the next feature
    assert!(run.outcome.ok, "workflow failed: {}", run.outcome.message);
    assert_eq!(run.goals.first().map(String::as_str), Some("interview"));
    remote.wait_for_feature_input().await;
}

#[tokio::test]
async fn full_workflow_asserts_each_state_transition() {
    // Given — no feature on the command line: the workflow starts on the client's own input, so no transition comes before
    // the client has subscribed
    let coder = a_coder().recipe("tdd").start().await;
    let mut remote = coder.remote_over_grpc().await;

    // When
    remote.submit_feature("Build auth").await;
    let run = remote.answer_first_options_until_complete().await;

    // Then
    assert!(run.outcome.ok, "workflow failed: {}", run.outcome.message);
    assert_eq!(
        run.transitions,
        TRANSITIONS.map(|(from, to)| (from.to_string(), to.to_string()))
    );
}
