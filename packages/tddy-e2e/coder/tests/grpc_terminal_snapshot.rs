//! The snapshot contract of a terminal: the first frame and every resync that is asked for is a full repaint flagged as a
//! snapshot, and the frames between them follow one another without a gap.
//!
//! The web client asks for a snapshot whenever it opens a terminal and checks the offsets of every frame.
//! Feature doc: docs/ft/daemon/terminal-sessions.md § Room-carried terminals

use std::time::Duration;

use pretty_assertions::assert_eq;
use tddy_e2e_coder::{a_coder, Terminal};

/// Reset to initial state: a snapshot can be written into a terminal that shows something else.
const RESET: &[u8] = b"\x1bc";
/// The first sequence that turns mouse tracking on.
const MOUSE_TRACKING_ON: &[u8] = b"\x1b[?1000h";

#[tokio::test]
async fn a_terminal_opens_with_a_snapshot_and_gets_another_when_it_asks() {
    // Given a program that waits for an answer
    let coder = a_coder().recipe("tdd").prompt("Build auth").start().await;
    coder.terminal().await.wait_for("Feature scope").await;

    // When
    let mut terminal = coder.terminal().await;
    terminal.request_snapshot().await;
    let opening = terminal.next_frame().await;

    // Then
    assert!(opening.output.snapshot, "the first frame is no snapshot");
    assert!(opening.output.data.starts_with(RESET));
    assert!(
        opening.screen.contains("Feature scope"),
        "{}",
        opening.screen
    );

    // When it asks again after some frames
    let mut end = opening.output.end_offset;
    for frame in terminal.frames_within(Duration::from_millis(1200)).await {
        assert!(!frame.output.snapshot, "a snapshot nobody asked for");
        assert_eq!(frame.output.start_offset, end);
        end = frame.output.end_offset;
    }
    terminal.request_snapshot().await;

    // Then the frames up to the snapshot leave no gap, and it draws the whole screen
    loop {
        let frame = terminal.next_frame().await;
        assert_eq!(frame.output.start_offset, end);
        end = frame.output.end_offset;
        if frame.output.snapshot {
            assert!(frame.output.data.starts_with(RESET));
            assert!(frame.screen.contains("Feature scope"), "{}", frame.screen);
            return;
        }
    }
}

/// A snapshot starts with a reset, which turns mouse tracking off in the client's terminal.
#[tokio::test]
async fn every_snapshot_is_followed_by_the_mouse_tracking_its_reset_turned_off() {
    // Given
    let coder = a_coder().recipe("tdd").mouse().start().await;
    let mut terminal = coder.terminal().await;
    wait_for_mouse_tracking(&mut terminal).await;

    // When / Then
    terminal.resize(30, 100).await;
    wait_for_mouse_tracking(&mut terminal).await;

    // When / Then
    terminal.request_snapshot().await;
    while !terminal.next_frame().await.output.snapshot {}
    wait_for_mouse_tracking(&mut terminal).await;
}

async fn wait_for_mouse_tracking(terminal: &mut Terminal) {
    let turns_it_on = |data: &[u8]| {
        data.windows(MOUSE_TRACKING_ON.len())
            .any(|bytes| bytes == MOUSE_TRACKING_ON)
    };
    while !turns_it_on(&terminal.next_frame().await.output.data) {}
}
