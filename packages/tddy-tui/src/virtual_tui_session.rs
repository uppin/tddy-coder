//! Starting a virtual TUI on a view: the [`VirtualTuis`] port's implementation.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use tokio::sync::mpsc;

use tddy_core::ViewConnection;
use tddy_fs_contract::Fs;

use crate::api::{VirtualTuiSession, VirtualTuis};
use crate::virtual_tui::run_virtual_tui;

/// The ONE entry point for creating a VirtualTui streaming session.
/// Calls the factory to obtain a `ViewConnection`, creates channels,
/// and spawns the VirtualTui thread.
pub fn start_virtual_tui_session(
    fs: Arc<dyn Fs>,
    factory: &(dyn Fn() -> Option<ViewConnection> + Send + Sync),
    mouse: bool,
) -> Option<VirtualTuiSession> {
    let conn = factory()?;
    log::trace!(
        "[BIDI_TRACE] start_virtual_tui_session: ViewConnection obtained, starting VirtualTui"
    );
    let (output_tx, output_rx) = mpsc::channel(64);
    let (input_tx, input_rx) = mpsc::channel(64);
    let shutdown = Arc::new(AtomicBool::new(false));
    run_virtual_tui(fs, conn, output_tx, input_rx, shutdown.clone(), mouse);
    Some(VirtualTuiSession {
        input_tx,
        output_rx,
        shutdown,
    })
}

/// Virtual TUIs on the views of one presenter.
pub struct PresenterVirtualTuis {
    /// The filesystem each session's virtual TUI reads and writes through.
    fs: Arc<dyn Fs>,
    factory: Arc<dyn Fn() -> Option<ViewConnection> + Send + Sync>,
    mouse: bool,
}

impl PresenterVirtualTuis {
    pub fn new(
        fs: Arc<dyn Fs>,
        factory: Arc<dyn Fn() -> Option<ViewConnection> + Send + Sync>,
        mouse: bool,
    ) -> Self {
        Self { fs, factory, mouse }
    }
}

impl VirtualTuis for PresenterVirtualTuis {
    fn open(&self) -> Option<VirtualTuiSession> {
        start_virtual_tui_session(Arc::clone(&self.fs), &*self.factory, self.mouse)
    }
}
