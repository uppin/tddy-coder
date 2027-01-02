//! The interface of `tddy-terminal-rpc`: the ports of a live terminal, its store, the control lease
//! and the login shell, the control-lease values, the terminal id and kind strings, the tmux values,
//! what a terminal is started as, the ports the service is served over and the port that serves them,
//! the snapshot-and-subscribe rule and the relay configuration. It serves nothing and opens nothing:
//! the bridge, the service and the relay are the implementation's.

mod control;
mod kinds;
mod launch;
mod login_shell;
mod relay;
mod service_ports;
mod session;
mod snapshot;
mod tmux;

pub use control::{ControlChange, ControlClaim, TerminalControl};
pub use kinds::{
    MAIN_TERMINAL_ID, SANDBOX_WRAPPER_KIND, TARGET_WRAPPER_KIND, TMUX_KIND, TMUX_NEW_KIND,
    TMUX_WRAPPER_KIND,
};
pub use launch::{TerminalDescriptor, TerminalKind, TerminalLaunch};
pub use login_shell::LoginShells;
pub use relay::PtyRelayConfig;
pub use service_ports::{
    GithubUserResolver, MainReattach, OsUserResolver, RecordedTerminalHistory, TerminalRoster,
    TerminalServing, TerminalSessionPorts, TmuxHost, DEFAULT_INITIAL_FRAME_BYTES,
};
pub use session::{TerminalSession, TerminalSessionStore};
pub use snapshot::{snapshot_and_subscribe, unsized_screen_refusal};
pub use tmux::{TmuxListing, TmuxSession};
