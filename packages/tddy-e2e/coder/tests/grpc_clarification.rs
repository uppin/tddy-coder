//! A feature given on the command line leads to clarification questions, and answering them completes the workflow.

use pretty_assertions::assert_eq;
use tddy_e2e_coder::{a_coder, RemoteStream};
use tddy_e2e_wire::remote::{app_mode_proto::Variant, server_message::Event};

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

#[tokio::test]
async fn a_client_that_connects_after_a_question_was_asked_is_told_the_question() {
    // Given a coder that has asked its first question, as its first client saw
    let coder = a_coder()
        .recipe("tdd")
        .prompt("CLARIFY test feature")
        .start()
        .await;
    let mut early = coder.remote_over_grpc().await;
    let asked = next_question(&mut early).await;

    // When a second client connects, with nothing new happening in the workflow
    let mut late = coder.remote_over_grpc().await;

    // Then it is told the same question
    assert_eq!(next_question(&mut late).await, asked);
}

/// The header of the next single-choice question the program asks this client.
async fn next_question(remote: &mut RemoteStream) -> String {
    loop {
        if let Event::ModeChanged(changed) = remote.next_event().await {
            if let Some(Variant::Select(select)) = changed.mode.and_then(|mode| mode.variant) {
                return select
                    .question
                    .expect("a question carries its question")
                    .header;
            }
        }
    }
}
