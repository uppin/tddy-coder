//! The registry of PTY masters over a real pseudo-terminal.

use std::sync::{Arc, Mutex};

use portable_pty::{native_pty_system, PtySize};
use tddy_pty::{PtyControl, PtyRegistry};
use tddy_task_api::api::TaskId;
use tddy_task_terminal::TerminalCapture;

#[tokio::test]
async fn insert_get_remove_round_trip() {
    // Given
    let registry = PtyRegistry::new();
    let task_id = TaskId::new();
    let pty_system = native_pty_system();
    let pair = pty_system
        .openpty(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })
        .expect("openpty");
    let control = PtyControl {
        master: Arc::new(Mutex::new(pair.master)),
        current_size: Arc::new(Mutex::new(PtySize {
            rows: 24,
            cols: 80,
            pixel_width: 0,
            pixel_height: 0,
        })),
        capture: Arc::new(Mutex::new(TerminalCapture::new())),
        terminal_id: "main".into(),
        kind: "claude-cli".into(),
    };

    // When
    registry.insert(task_id.clone(), control).await;

    // Then
    assert!(registry.get(&task_id).await.is_some());
    registry.remove(&task_id).await;
    assert!(registry.get(&task_id).await.is_none());
}
