//! The terminal UI of a run, as a port: what is drawn in the terminal the program was started in.
//!
//! The coder says which presenter view to show; the UI that draws it is built by the binary, behind
//! [`LocalTui`].

use std::sync::atomic::AtomicBool;

/// What the terminal UI of a run shows.
pub struct LocalTuiSession {
    pub view: tddy_core::ViewConnection,
    /// Shows the debug area.
    pub debug: bool,
    pub mouse: bool,
}

/// The UI a run shows in the terminal it was started in, implemented by the binary's wiring.
pub trait LocalTui: Send + Sync {
    /// Draws until the person quits or `shutdown` is set. Ctrl+C sets `shutdown`.
    fn run(&self, session: LocalTuiSession, shutdown: &AtomicBool) -> anyhow::Result<()>;

    /// Gives the terminal back the mode it had before [`LocalTui::run`]. Does nothing when it is not
    /// drawn on.
    fn restore_terminal(&self) -> std::io::Result<()>;
}
