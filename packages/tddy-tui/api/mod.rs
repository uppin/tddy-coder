//! What a transport names to stream a virtual TUI without rendering one.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use tokio::sync::mpsc;

/// Written to a VirtualTui's input to make its next render a full repaint of the screen (the
/// buffers are cleared, so nothing is diffed against what the client already shows). Unlike a
/// resize it leaves the grid as it is. The terminal service uses it to answer a snapshot request.
pub const VIRTUAL_TUI_REPAINT_REQUEST: &[u8] = b"\x1b]repaint\x07";

/// A running VirtualTui session: send keyboard bytes via `input_tx`,
/// receive ANSI output bytes via `output_rx`, signal `shutdown` to stop.
pub struct VirtualTuiSession {
    pub input_tx: mpsc::Sender<Vec<u8>>,
    pub output_rx: mpsc::Receiver<Vec<u8>>,
    pub shutdown: Arc<AtomicBool>,
}

/// Opens virtual TUIs, each on a view of its own.
pub trait VirtualTuis: Send + Sync {
    /// Starts one, or `None` when there is no view to attach it to.
    fn open(&self) -> Option<VirtualTuiSession>;
}
