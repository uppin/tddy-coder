//! A feature given on the command line leads to clarification questions, and answering them completes the workflow.

use pretty_assertions::assert_eq;
use tddy_e2e_coder::a_coder;

#[tokio::test]
async fn clarification_flow_submit_answer_select_workflow_completes() {
    // Given
    let coder = a_coder()
        .recipe("tdd")
        .prompt("CLARIFY test feature")
        .start()
        .await;
    let mut remote = coder.remote_over_grpc().await;

    // When
    let run = remote.answer_first_options_until_complete().await;

    // Then
    assert_eq!(
        run.questions,
        ["Feature scope", "Constraints", "Permission"]
    );
    assert!(run.outcome.ok, "workflow failed: {}", run.outcome.message);
}
