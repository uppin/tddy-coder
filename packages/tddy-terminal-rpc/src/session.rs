//! Transport-agnostic terminal-session abstraction shared by the daemon and coder bridge
//! functions in [`crate::bridge`].
//!
//! [`TerminalSession`] mirrors the live-handle shape both backends already expose (a broadcast of
//! stdout bytes, a rolling [`TerminalCapture`] ring, a `pty_done` watch, an async resize, an input
//! sink, and an applied-input-offset watch). [`TerminalSessionStore`] resolves a `(session_id,
//! terminal_id)` to a live [`TerminalSession`]; the daemon impl applies OS-user impersonation and
//! session-token auth, the coder impl does neither.

use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use bytes::Bytes;
use tddy_task_terminal::{ScreenSnapshot, TerminalCapture};
use tokio::sync::{broadcast, watch};

/// Why a `SNAPSHOT` open is refused while the terminal's screen model does not know the PTY's size.
pub(crate) fn unsized_screen_refusal() -> tddy_rpc::Status {
    tddy_rpc::Status::failed_precondition(
        "the terminal's size is unknown, so its screen cannot be snapshotted",
    )
}

/// A terminal's visible state and a live-output receiver that starts exactly where it ends, for
/// any holder of a capture and its broadcast — [`TerminalSession::snapshot_and_subscribe`], and a
/// PTY handle that serves the room wire without being a [`TerminalSession`].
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

/// A live terminal a streaming RPC attaches to: the broadcast fan-out of stdout bytes, the rolling
/// replay ring, the process-exit watch, and the resize / input / ACK controls.
///
/// Every method returns a fresh handle (a new broadcast/watch receiver, a cloned capture arc) so a
/// bridge can subscribe without taking ownership of the session.
#[async_trait]
pub trait TerminalSession: Send + Sync {
    /// The rolling replay ring. The bridge locks this to read the mode prologue and the
    /// last-frame / history chunks.
    fn capture(&self) -> Arc<Mutex<TerminalCapture>>;

    /// Subscribe to live stdout bytes. Subscribe BEFORE snapshotting the capture ring so bytes
    /// produced between the snapshot and the first recv are still delivered.
    fn subscribe_stdout(&self) -> broadcast::Receiver<Bytes>;

    /// The terminal's visible state and a live-output receiver that starts exactly where it ends.
    ///
    /// Both are taken under the capture lock, which every producer holds while it appends and
    /// broadcasts, so the receiver yields precisely the bytes from `snapshot.offset` on: none lost,
    /// none repeated. Refused with `FAILED_PRECONDITION` while the screen model does not know the
    /// PTY's size ([`TerminalCapture::snapshot`] is `None`).
    fn snapshot_and_subscribe(
        &self,
    ) -> Result<(ScreenSnapshot, broadcast::Receiver<Bytes>), tddy_rpc::Status> {
        snapshot_and_subscribe(&self.capture(), || self.subscribe_stdout())
    }

    /// Watch for child-process exit; the bridge ends the output stream when this fires.
    fn subscribe_pty_done(&self) -> watch::Receiver<bool>;

    /// Watch the applied-input-offset for ACK frames interleaved on the output stream.
    fn subscribe_acked_offset(&self) -> watch::Receiver<u64>;

    /// Whether this terminal has a PTY master to resize.
    ///
    /// `true` by default. A terminal answering `false` has no SIGWINCH — [`Self::resize`] cannot
    /// change anything — so the bridge neither resizes it nor drains its broadcast afterwards. The
    /// drain exists to discard output produced *before* a resize took effect; with no resize it
    /// would instead discard live bytes that no replay chunk covers, leaving the client a gap.
    fn resizable(&self) -> bool {
        true
    }

    /// Whether driving this terminal's input is gated on the session's control lease.
    ///
    /// `true` by default. The lease exists so two browser *screens* cannot fight over one
    /// terminal, so a terminal answering `false` is one whose input does not come from a competing
    /// screen: the process that owns the PTY itself, forwarding its own I/O over this surface. Such
    /// a caller holds no control token and has no way to claim one, so a host must neither demand
    /// one when the stream opens nor re-check one per chunk — a screen claiming control would
    /// otherwise sever the owner's own input, silently, while output kept flowing.
    fn requires_control(&self) -> bool {
        true
    }

    /// Resize the PTY (SIGWINCH) to the given dimensions. Never called on a terminal that reports
    /// itself not [`resizable`](Self::resizable).
    async fn resize(&self, rows: u16, cols: u16);

    /// Forward input to the PTY stdin, intercepting an embedded OSC resize escape, and advance the
    /// applied-input offset.
    fn send_input(&self, data: Bytes, input_offset: u64);

    /// Nudge the child to redraw at the current PTY size. The default is a no-op; the daemon
    /// overrides it to issue a second SIGWINCH so TUIs that don't redraw on resize still produce a
    /// fresh post-resize frame for the bridge to forward.
    fn trigger_redraw(&self) {}
}

/// Resolves a `(session_id, terminal_id)` to a live [`TerminalSession`]. The daemon impl applies
/// session-token auth and OS-user mapping; the coder impl resolves from its in-memory terminal
/// manager. Returns `None` when the session or terminal is unknown or no longer running.
#[async_trait]
pub trait TerminalSessionStore: Send + Sync {
    async fn get_terminal(
        &self,
        session_id: &str,
        terminal_id: &str,
    ) -> Option<Arc<dyn TerminalSession>>;
}
