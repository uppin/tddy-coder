//! `tddy-coder` in a terminal of its own, as a person starts it.

use tddy_e2e_coder::{a_coder, Key};

#[tokio::test]
async fn a_question_is_shown_with_its_options_and_answered_with_a_key() {
    // Given
    let (_coder, mut terminal) = a_coder()
        .recipe("tdd")
        .prompt("Build auth")
        .start_in_a_terminal()
        .await;
    let screen = terminal.wait_for("Feature scope").await;
    for option in ["New API endpoint", "UI component", "Data pipeline"] {
        assert!(screen.contains(option), "no `{option}` in\n{screen}");
    }

    // When
    terminal.press(Key::Enter).await;

    // Then the next question takes its place
    let screen = terminal.wait_for("Constraints").await;
    assert!(!screen.contains("Feature scope"), "{screen}");
}

#[tokio::test]
async fn a_workflow_led_by_a_remote_client_ends_on_the_programs_own_terminal_too() {
    // Given
    let (coder, mut terminal) = a_coder().recipe("tdd").start_in_a_terminal().await;
    terminal.wait_for("Type your feature description").await;
    let mut remote = coder.remote_over_grpc().await;

    // When
    remote.submit_feature("Build auth").await;
    let run = remote.answer_first_options_until_complete().await;

    // Then
    assert!(run.outcome.ok, "workflow failed: {}", run.outcome.message);
    terminal.wait_for("State: DocsUpdated").await;
    terminal.wait_for("Goal: end").await;
}
