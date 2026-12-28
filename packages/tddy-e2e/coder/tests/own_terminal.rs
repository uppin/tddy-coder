//! `tddy-coder` in a terminal of its own, as a person starts it.

use pretty_assertions::assert_eq;
use tddy_e2e_coder::{a_coder, Key};

/// The states the workflow passes, each named once however often it is announced; `grpc_full_workflow` has every
/// announcement.
const STATES: [&str; 17] = [
    "Interviewing",
    "Interviewed",
    "Planned",
    "AcceptanceTesting",
    "AcceptanceTestsReady",
    "RedTesting",
    "RedTestsReady",
    "GreenImplementing",
    "GreenComplete",
    "Evaluating",
    "Evaluated",
    "Validating",
    "ValidateComplete",
    "Refactoring",
    "RefactorComplete",
    "UpdatingDocs",
    "DocsUpdated",
];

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
    let mut states: Vec<&str> = run.transitions.iter().map(|(_, to)| to.as_str()).collect();
    states.dedup();
    assert_eq!(states, STATES);
    terminal.wait_for("State: DocsUpdated").await;
    terminal.wait_for("Goal: end").await;
}
