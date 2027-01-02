//! The interface of `tddy-pty`: what a PTY is spawned from and reports, the registry of live PTY
//! masters, and the [`PtySpawner`] port. It spawns nothing: the pump and the pseudo-terminal are
//! the implementation's.
//!
//! The values and the port live in the contract part (`tddy-pty-contract`), which a test's
//! spawner may depend on, so this interface re-exports them at their old paths.

#[cfg(unix)]
pub use tddy_pty_contract::AdoptedPtySpec;
pub use tddy_pty_contract::{
    ExitCodeInOutput, PtyControl, PtyEnvBase, PtyExitHook, PtyReady, PtyRegistry, PtySpawnSpec,
    PtySpawner, DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS, TERMINAL_VARIABLES,
};
