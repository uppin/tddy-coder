//! What a person at a terminal attached over gRPC sees while they work with `tddy-coder`.

use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_e2e_coder::{a_coder, Key};

#[tokio::test]
async fn keys_lead_the_workflow_from_question_to_question() {
    // Given
    let coder = a_coder().recipe("tdd").prompt("Build auth").start().await;
    let mut terminal = coder.terminal().await;
    terminal.wait_for("Feature scope").await;

    // When — the first question, the second, then the plan approved with the second entry of its menu
    terminal.press(Key::Enter).await;
    terminal.wait_for("Constraints").await;
    terminal.press(Key::Enter).await;
    terminal.wait_for("> View").await;
    terminal.press(Key::Down).await;
    terminal.wait_for("> Approve").await;
    terminal.press(Key::Enter).await;

    // Then
    let screen = terminal.wait_for("Allow creating test files").await;
    assert!(screen.contains("Goal: acceptance-tests"), "{screen}");
}

/// The status bar pulses about once a second while the program waits. A redraw of every 200 ms tick would send about ten
/// frames in the two seconds, each with its cursor frame.
#[tokio::test]
async fn a_waiting_program_redraws_seldom_but_does_redraw() {
    // Given a question nobody answers
    let coder = a_coder().recipe("tdd").prompt("Build auth").start().await;
    let mut terminal = coder.terminal().await;
    terminal.wait_for("Feature scope").await;
    terminal.frames_within(Duration::from_millis(500)).await;

    // When
    let frames = terminal.frames_within(Duration::from_secs(2)).await;

    // Then
    assert!(
        (1..=12).contains(&frames.len()),
        "{} frames in two seconds",
        frames.len()
    );
}

#[tokio::test]
async fn a_moved_selection_stays_where_it_is_while_the_screen_is_redrawn() {
    // Given
    let coder = a_coder()
        .recipe("tdd")
        .prompt("SKIP_QUESTIONS Build auth")
        .start()
        .await;
    let mut terminal = coder.terminal().await;
    terminal.wait_for("> View").await;
    terminal.press(Key::Down).await;
    terminal.press(Key::Enter).await;
    terminal.wait_for("> Yes").await;

    // When
    terminal.press(Key::Down).await;
    terminal.wait_for("> No").await;

    // Then
    let redrawn = terminal.frames_within(Duration::from_secs(2)).await;
    assert!(!redrawn.is_empty(), "nothing was redrawn in two seconds");
    for frame in redrawn {
        assert!(
            frame.screen.contains("> No") && !frame.screen.contains("> Yes"),
            "the selection moved back:\n{}",
            frame.screen
        );
    }
}

#[tokio::test]
async fn a_terminal_shrunk_and_grown_again_shows_everything_once() {
    // Given
    let coder = a_coder().recipe("tdd").prompt("Build auth").start().await;
    let mut terminal = coder.terminal().await;
    terminal.wait_for("Feature scope").await;
    terminal.wait_for("PgUp/PgDn scroll").await;

    // When
    terminal.resize(14, 80).await;
    let shrunk = terminal.screen();
    terminal.resize(24, 80).await;
    let grown = terminal.screen();

    // Then
    for screen in [shrunk, grown] {
        for text in ["Feature scope", "PgUp/PgDn scroll", "Enter select"] {
            assert_eq!(screen.matches(text).count(), 1, "`{text}` in\n{screen}");
        }
    }
}

/// Every typed character is echoed, in order, over many lines.
#[tokio::test]
async fn a_long_text_typed_key_by_key_is_echoed_whole() {
    // Given a terminal so tall that the prompt never scrolls
    let coder = a_coder().recipe("tdd").plain_prompt().start().await;
    let mut terminal = coder.terminal().await;
    terminal.wait_for("Type your feature description").await;
    terminal.resize(10_000, 80).await;
    let text: String = (0..10)
        .map(|part| format!("#SEG-{part}:{}", "a".repeat(93)))
        .collect();
    assert_eq!(text.len(), 1_000);

    // When
    terminal.type_text(&text).await;

    // Then
    terminal
        .wait_until("the whole text", |screen| {
            screen
                .split_whitespace()
                .collect::<String>()
                .contains(&text)
        })
        .await;
}
