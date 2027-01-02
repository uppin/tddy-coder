//! The interface of `tddy-pty`: what a PTY is spawned from and reports, the registry of live PTY
//! masters, and the [`PtySpawner`] port. It spawns nothing: the pump and the pseudo-terminal are
//! the implementation's.

use tddy_pty_contract::exit_status;
mod registry;
mod spawn;
mod spawner;
mod terminal_variables;

pub use exit_status::ExitCodeInOutput;
pub use registry::{PtyControl, PtyRegistry};
pub use spawn::{
    PtyEnvBase, PtyExitHook, PtyReady, PtySpawnSpec, DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS,
};
pub use spawner::PtySpawner;
pub use terminal_variables::TERMINAL_VARIABLES;
