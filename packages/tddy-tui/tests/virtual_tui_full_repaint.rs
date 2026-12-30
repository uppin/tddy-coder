//! A full repaint draws the whole screen: the client that gets it starts from a blank one.
//!
//! The test process has no terminal of its own, as a program started by a daemon has none.

use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use rstest::rstest;
use tokio::sync::{broadcast, mpsc};
use tokio::time::timeout;

use tddy_core::{AppMode, CriticalPresenterState, PresenterState, ViewConnection};
use tddy_tui::api::VIRTUAL_TUI_REPAINT_REQUEST;
use tddy_tui::run_virtual_tui;

/// What every full repaint starts with.
const CLEAR_AND_HOME: &[u8] = b"\x1b[2J\x1b[H";

#[rstest]
#[case::a_repaint_request(VIRTUAL_TUI_REPAINT_REQUEST)]
#[case::a_resize_to_the_same_size(b"\x1b]resize;80;24\x07")]
#[tokio::test]
async fn a_full_repaint_draws_the_whole_screen(#[case] request: &[u8]) {
    // Given
    let mut terminal = AVirtualTerminal::waiting_for_a_feature();
    assert_shows_the_whole_screen(&terminal.next_full_repaint().await);

    // When
    terminal.input.send(request.to_vec()).await.unwrap();

    // Then
    assert_shows_the_whole_screen(&terminal.next_full_repaint().await);
}

/// The prompt and the status bar: neither changes between two repaints, so both are missing from one that only draws
/// what changed.
fn assert_shows_the_whole_screen(repaint: &[u8]) {
    let text = text_without_spaces(repaint);
    for part in ["Typeyourfeaturedescription", "PgUp/PgDnscroll"] {
        assert!(text.contains(part), "no `{part}` in the repaint: {text:?}");
    }
}

struct AVirtualTerminal {
    input: mpsc::Sender<Vec<u8>>,
    output: mpsc::Receiver<Vec<u8>>,
    shutdown: Arc<AtomicBool>,
    /// Held so that the terminal stays connected to a presenter.
    _events: broadcast::Sender<tddy_core::PresenterEvent>,
}

impl AVirtualTerminal {
    fn waiting_for_a_feature() -> Self {
        let (events, event_rx) = broadcast::channel(16);
        let (intent_tx, _) = std::sync::mpsc::channel();
        let connection = ViewConnection {
            state_snapshot: PresenterState {
                agent: "test".to_string(),
                model: "test".to_string(),
                mode: AppMode::FeatureInput,
                current_goal: None,
                current_state: None,
                workflow_session_id: None,
                goal_start_time: Instant::now(),
                activity_log: vec![],
                inbox: vec![],
                should_quit: false,
                exit_action: None,
                plan_refinement_pending: false,
                skills_project_root: None,
                active_worktree_display: None,
            },
            event_rx,
            intent_tx,
            critical_state: Arc::new(Mutex::new(CriticalPresenterState::default())),
        };
        let (output_tx, output) = mpsc::channel(64);
        let (input, input_rx) = mpsc::channel(64);
        let shutdown = Arc::new(AtomicBool::new(false));
        run_virtual_tui(
            tddy_fs_testing::disk_fs(),
            connection,
            output_tx,
            input_rx,
            shutdown.clone(),
            false,
        );
        Self {
            input,
            output,
            shutdown,
            _events: events,
        }
    }

    async fn next_full_repaint(&mut self) -> Vec<u8> {
        timeout(Duration::from_secs(5), async {
            loop {
                let frame = self.output.recv().await.expect("the terminal ended");
                if frame.starts_with(CLEAR_AND_HOME) {
                    return frame;
                }
            }
        })
        .await
        .expect("no full repaint within 5s")
    }
}

impl Drop for AVirtualTerminal {
    fn drop(&mut self) {
        self.shutdown.store(true, Ordering::Relaxed);
    }
}

/// The text a frame draws, without its CSI sequences and spaces: a space on a blank screen is skipped, not written.
fn text_without_spaces(frame: &[u8]) -> String {
    let frame = String::from_utf8_lossy(frame);
    let mut chars = frame.chars();
    let mut text = String::new();
    while let Some(c) = chars.next() {
        if c == '\u{1b}' {
            chars.next(); // the `[`
            chars.by_ref().find(|c| ('\u{40}'..='\u{7e}').contains(c));
        } else if !c.is_whitespace() {
            text.push(c);
        }
    }
    text
}
