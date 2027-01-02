//! What a caller of `tddy-cli-sessions` holds to spawn, watch and record a session's main
//! terminal: the ports ([`MainTerminals`], [`SessionTerminal`]) and the values they take.
//!
//! Which PTY runs the terminal, how launch flags are spliced into its argv and where its recording
//! is written stay in `tddy-cli-sessions`, which implements the ports.

mod exit_hook;
mod main_terminals;
mod session_terminal;

pub use exit_hook::ExitHook;
pub use main_terminals::{MainTerminals, RenderedMain};
pub use session_terminal::SessionTerminal;
