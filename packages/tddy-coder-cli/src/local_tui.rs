//! [`LocalTui`] over `tddy-tui`.

use std::sync::atomic::AtomicBool;
use std::sync::Arc;

use tddy_coder::{LocalTui, LocalTuiSession};

/// [`LocalTui`] over `tddy-tui`, with its files read through `fs`.
pub struct TerminalLocalTui {
    fs: Arc<dyn tddy_fs::Fs>,
}

impl TerminalLocalTui {
    pub fn new(fs: Arc<dyn tddy_fs::Fs>) -> Self {
        Self { fs }
    }
}

impl LocalTui for TerminalLocalTui {
    fn run(&self, session: LocalTuiSession, shutdown: &AtomicBool) -> anyhow::Result<()> {
        tddy_tui::run_event_loop(
            self.fs.clone(),
            session.view,
            shutdown,
            None,
            session.debug,
            session.mouse,
        )
    }

    fn restore_terminal(&self) -> std::io::Result<()> {
        tddy_tui::disable_raw_mode()
    }
}
