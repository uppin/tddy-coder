//! The daemon's CLI session PTY runtime, split out of `tddy-session-lifecycle` by `#carve` 21/21.
// The interface: the `tddy_cli_sessions_api` crate, built from the `api/` directory beside `src/`.
pub use tddy_cli_sessions_api::api;

pub mod cli_session_manager;
pub mod process_start;
pub mod pty_runtime;
pub mod session_toolcall;
pub mod tab_roster_store;
pub mod tmux;
pub mod tmux_location;

#[cfg(test)]
mod tmux_location_tests;
