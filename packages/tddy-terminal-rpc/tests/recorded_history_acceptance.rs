//! `GetTerminalHistory` for a terminal that is no longer running answers from the host's recording
//! of it — and a running terminal never reads that recording.
//!
//! Feature: docs/ft/daemon/terminal-sessions.md § History of a stopped agent terminal

mod support;

use support::{a_history_request, TerminalServiceHost};
use tddy_task_terminal::CaptureRecording;
use tddy_terminal_rpc_interface::proto::terminal_session::{
    GetTerminalHistoryRequest, TerminalHistoryChunk,
};

/// What a stopped agent terminal left behind: ten bytes, the first 100 already evicted.
fn a_recording_of_a_stopped_agent() -> CaptureRecording {
    CaptureRecording {
        start_offset: 100,
        end_offset: 110,
        data: b"recorded!!".to_vec(),
    }
}

#[tokio::test]
async fn a_stopped_main_terminal_answers_history_from_its_recording() {
    // Given a session whose agent terminal stopped, leaving a recording
    let host =
        TerminalServiceHost::serving_a_recorded_main_terminal(a_recording_of_a_stopped_agent());

    // When the client fills history forward from the oldest retained byte
    let chunks: Vec<TerminalHistoryChunk> = host
        .all_frames("GetTerminalHistory", a_history_request())
        .await;

    // Then it is handed the recording's first bounded chunk, at the recording's offsets
    assert_eq!(
        chunks,
        vec![TerminalHistoryChunk {
            data: b"reco".to_vec(),
            start_offset: 100,
            end_offset: 104,
            at_oldest: true,
            at_end: false,
        }]
    );
}

#[tokio::test]
async fn a_running_main_terminal_never_reads_its_recording() {
    // Given a running agent terminal and an older recording of it
    let host = TerminalServiceHost::serving_main_terminal_with_a_stale_recording(
        b"0123456789",
        a_recording_of_a_stopped_agent(),
    );

    // When the client fills history
    let chunks: Vec<TerminalHistoryChunk> = host
        .all_frames("GetTerminalHistory", a_history_request())
        .await;

    // Then the live ring answers
    assert_eq!(
        chunks,
        vec![TerminalHistoryChunk {
            data: b"0123".to_vec(),
            start_offset: 0,
            end_offset: 4,
            at_oldest: true,
            at_end: false,
        }]
    );
}

/// A stopped agent's recording of four three-byte lines, at the offsets the live ring held.
fn a_recording_of_four_lines() -> CaptureRecording {
    CaptureRecording {
        start_offset: 100,
        end_offset: 112,
        data: b"l0\nl1\nl2\nl3\n".to_vec(),
    }
}

#[tokio::test]
async fn a_windowed_fill_of_a_stopped_terminal_opens_at_the_recordings_window_start() {
    // Given a stopped agent whose recording holds four three-byte lines, and a client whose page
    // scrollback retains only the last two
    let host = TerminalServiceHost::serving_a_recorded_main_terminal(a_recording_of_four_lines());
    let request = GetTerminalHistoryRequest {
        window_lines: 2,
        ..a_history_request()
    };

    // When the client fills history forward
    let chunks: Vec<TerminalHistoryChunk> = host.all_frames("GetTerminalHistory", request).await;

    // Then the fill opens at the recording's third line (offset 106) — the lines the page would
    // discard are never transferred, exactly as the live ring's window clamp does
    assert_eq!(
        chunks,
        vec![TerminalHistoryChunk {
            data: b"l2\nl".to_vec(),
            start_offset: 106,
            end_offset: 110,
            at_oldest: false,
            at_end: false,
        }]
    );
}

#[tokio::test]
async fn a_window_wider_than_the_recording_answers_as_the_unwindowed_fill_did() {
    // Given the same stopped agent's recording, and a window far wider than it holds
    let host = TerminalServiceHost::serving_a_recorded_main_terminal(a_recording_of_four_lines());
    let request = GetTerminalHistoryRequest {
        window_lines: 50_000,
        ..a_history_request()
    };

    // When the client fills history forward
    let chunks: Vec<TerminalHistoryChunk> = host.all_frames("GetTerminalHistory", request).await;

    // Then the whole recording is the window: the answer is the unwindowed one
    assert_eq!(
        chunks,
        vec![TerminalHistoryChunk {
            data: b"l0\nl".to_vec(),
            start_offset: 100,
            end_offset: 104,
            at_oldest: true,
            at_end: false,
        }]
    );
}
