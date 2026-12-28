//! What a participant of a LiveKit room sees of the terminal of `tddy-coder` in the same room, as the web client does.
//!
//! The program runs in the mode the daemon starts it in: it has no terminal and no stdio, and its clients are in the room.

use pretty_assertions::assert_eq;
use tddy_e2e_coder::{a_coder, CoderLaunch, CoderProcess, Key, Terminal};
use tddy_e2e_livekit::{a_room, Room};

const PROMPT: &str = "Type your feature description";

fn a_coder_in(room: &Room) -> CoderLaunch {
    a_coder().daemon().in_room(room.seat("coder")).recipe("tdd")
}

async fn a_terminal_of(coder: &mut CoderProcess, room: &Room, participant: &str) -> Terminal {
    let mut terminal = room.join(participant).await.terminal_of(coder).await;
    terminal.wait_for(PROMPT).await;
    terminal
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn keys_lead_the_workflow_from_the_feature_to_its_tests() {
    // Given
    let room = a_room();
    let mut coder = a_coder_in(&room).start().await;
    let mut terminal = a_terminal_of(&mut coder, &room, "client").await;

    // When — the feature, its two questions, then the plan approved with the second entry of its menu
    terminal.type_text("Build auth").await;
    terminal.press(Key::Enter).await;
    terminal.wait_for("Feature scope").await;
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

/// Every typed character is echoed, in order, over many lines.
#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_long_text_typed_key_by_key_is_echoed_whole() {
    // Given a terminal so tall that the prompt never scrolls
    let room = a_room();
    let mut coder = a_coder_in(&room).plain_prompt().start().await;
    let mut terminal = a_terminal_of(&mut coder, &room, "client").await;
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

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn every_participant_has_a_terminal_of_its_own_on_the_same_workflow() {
    // Given
    let room = a_room();
    let mut coder = a_coder_in(&room).start().await;
    let mut first = a_terminal_of(&mut coder, &room, "first").await;
    let mut second = a_terminal_of(&mut coder, &room, "second").await;
    first.type_text("Build auth").await;
    first.press(Key::Enter).await;
    first.wait_for("Feature scope").await;
    second.wait_for("Feature scope").await;

    // When the first answers and leaves
    first.press(Key::Enter).await;
    first.wait_for("Constraints").await;
    drop(first);

    // Then the second sees the next question, and can answer it
    second.wait_for("Constraints").await;
    second.press(Key::Enter).await;
    second.wait_for("Plan generated").await;
}
