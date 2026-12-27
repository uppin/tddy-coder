//! Several terminals attached to one `tddy-coder`, at once and one after the other.

use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_e2e_coder::{a_coder, Key};

#[tokio::test]
async fn every_client_has_a_terminal_of_its_own_on_the_same_workflow() {
    // Given
    let coder = a_coder().recipe("tdd").prompt("Build auth").start().await;
    let mut first = coder.terminal().await;
    let mut second = coder.terminal().await;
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

#[tokio::test]
async fn a_smaller_second_terminal_leaves_the_first_as_it_is() {
    // Given
    let coder = a_coder().recipe("tdd").prompt("Build auth").start().await;
    let mut first = coder.terminal().await;
    first.wait_for("Feature scope").await;
    first.frames_within(Duration::from_millis(500)).await;
    let before = first.screen();

    // When
    let mut second = coder.terminal().await;
    second.resize(16, 60).await;

    // Then both show the question, and the first exactly what it showed
    second.wait_for("Feature scope").await;
    first.frames_within(Duration::from_millis(1500)).await;
    assert_eq!(
        without_the_clock(&first.screen()),
        without_the_clock(&before)
    );
}

/// The parts of the status bar that change while the program waits: the pulsing dot and the elapsed seconds.
fn without_the_clock(screen: &str) -> String {
    let is_elapsed = |field: &str| {
        let seconds = field.trim().strip_suffix('s');
        seconds.is_some_and(|seconds| seconds.parse::<u32>().is_ok())
    };
    screen
        .replace(['•', '●'], "·")
        .split('│')
        .map(|field| if is_elapsed(field) { " Ns " } else { field })
        .collect::<Vec<_>>()
        .join("│")
}

#[tokio::test]
async fn a_client_that_comes_back_gets_the_whole_screen_with_its_selection() {
    // Given a client that has moved the selection to the second option
    let coder = a_coder()
        .recipe("tdd")
        .prompt("SKIP_QUESTIONS Build auth")
        .start()
        .await;
    let mut before = coder.terminal().await;
    before.wait_for("> View").await;
    before.press(Key::Down).await;
    before.press(Key::Enter).await;
    before.wait_for("> Yes").await;
    before.press(Key::Down).await;
    before.wait_for("> No").await;
    // The program notes the selection on its own time and shows no sign of it, so it is given a moment.
    before.frames_within(Duration::from_millis(300)).await;

    // When
    drop(before);
    let mut after = coder.terminal().await;
    let opening = after.next_frame().await;

    // Then the first frame alone draws the screen, on whatever was there
    let data = &opening.output.data;
    assert!(
        data.starts_with(b"\x1bc\x1b[2J\x1b[H"),
        "it does not start with a reset, a clear and a home: {:?}",
        String::from_utf8_lossy(&data[..data.len().min(16)])
    );
    let screen = opening.screen;
    for text in ["Allow creating test files", "> No", "Enter select"] {
        assert!(screen.contains(text), "no `{text}` in\n{screen}");
    }
    assert!(
        !screen.contains("> Yes"),
        "the selection was reset:\n{screen}"
    );
}
