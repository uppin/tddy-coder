//! The contract of `tddy-pty`: what a PTY is spawned or adopted from and reports, the registry of
//! live PTY masters, and the [`PtySpawner`] port. It spawns nothing: the pump and the
//! pseudo-terminal are an implementation's.

#[cfg(unix)]
pub mod adopted_spec;
pub mod exit_status;
pub mod registry;
pub mod spawn;
pub mod spawner;
pub mod terminal_variables;

#[cfg(unix)]
pub use adopted_spec::AdoptedPtySpec;
pub use exit_status::ExitCodeInOutput;
pub use registry::{PtyControl, PtyRegistry};
pub use spawn::{
    PtyEnvBase, PtyExitHook, PtyReady, PtySpawnSpec, DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS,
};
pub use spawner::PtySpawner;
pub use terminal_variables::TERMINAL_VARIABLES;
