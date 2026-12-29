//! A terminal's visible state paired with the live output that follows it.

use std::sync::Mutex;

use bytes::Bytes;
use tddy_task_terminal::{ScreenSnapshot, TerminalCapture};
use tokio::sync::broadcast;

/// Why a `SNAPSHOT` open is refused while the terminal's screen model does not know the PTY's size.
pub fn unsized_screen_refusal() -> tddy_rpc::Status {
    tddy_rpc::Status::failed_precondition(
        "the terminal's size is unknown, so its screen cannot be snapshotted",
    )
}

/// A terminal's visible state and a live-output receiver that starts exactly where it ends, for
/// any holder of a capture and its broadcast — `TerminalSession::snapshot_and_subscribe`, and a
/// PTY handle that serves the room wire without being a `TerminalSession`.
///
/// `subscribe` is called while `capture` is locked. Every producer holds that lock while it appends
/// and broadcasts, so the receiver yields precisely the bytes from `snapshot.offset` on: none lost,
/// none repeated. Refused with `FAILED_PRECONDITION` while the screen model does not know the PTY's
/// size, and with `INTERNAL` when the capture is poisoned.
pub fn snapshot_and_subscribe(
    capture: &Mutex<TerminalCapture>,
    subscribe: impl FnOnce() -> broadcast::Receiver<Bytes>,
) -> Result<(ScreenSnapshot, broadcast::Receiver<Bytes>), tddy_rpc::Status> {
    let capture = capture
        .lock()
        .map_err(|_| tddy_rpc::Status::internal("the terminal capture is poisoned"))?;
    let snapshot = capture.snapshot().ok_or_else(unsized_screen_refusal)?;
    let live = subscribe();
    drop(capture);
    Ok((snapshot, live))
}
