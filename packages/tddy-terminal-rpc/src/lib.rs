//! `tddy-terminal-rpc` — unified PTY-over-RPC bridge shared by `tddy-daemon`, `tddy-coder`, and
//! `tddy-tools`.
//!
//! **Serves** `terminal_session.TerminalSessionService` (the terminal-streaming RPCs previously
//! duplicated between the daemon's gRPC `ConnectionService` and the coder's LiveKit
//! `SessionConnectionServiceRpc`), whose generated messages, server and client are the
//! `tddy-terminal-rpc-interface` crate: [`build_terminal_session_entry`] registers all nine methods over
//! any `tddy-rpc` transport, and that crate's `TerminalSessionServiceTonicAdapter` serves the same
//! implementation over gRPC / Connect-HTTP. It also owns the streaming bridge functions, over the
//! [`api::TerminalSession`] / [`api::TerminalSessionStore`] ports:
//! ([`serve_stream_terminal_output`], [`serve_get_terminal_history`], [`serve_send_terminal_input`])
//! they consolidate the resize / capture-replay / broadcast-subscribe / ACK-framing logic.
//!
//! Replay model: a reconnecting client is shown the current last frame first
//! (`TerminalCapture::replay_last`); older bytes are fetched on demand via
//! [`serve_get_terminal_history`] as the user scrolls up, terminating when a chunk arrives with
//! `at_oldest = true`.

pub use tddy_terminal_rpc_api::api;

pub mod bridge;
pub mod local_pty_relay;
mod local_terminal;
pub mod login_shell;
pub mod pty_relay;
pub mod pty_runtime;
pub mod service;
pub mod tddy_user_config;

pub use bridge::{
    serve_get_terminal_history, serve_get_terminal_history_with, serve_send_terminal_input,
    serve_send_terminal_input_to, serve_stream_session_terminal_io_with,
    serve_stream_terminal_output, serve_stream_terminal_output_with,
};
pub use login_shell::login_shell_for;
pub use service::{
    build_terminal_session_entry, requested_kind, requested_wrapped_kind, ControlChange,
    ControlClaim, GithubUserResolver, MainReattach, NoMainReattach, NoRecordedHistory, NoTmux,
    OsUserResolver, RecordedTerminalHistory, ServedTerminals, TerminalDescriptor, TerminalKind,
    TerminalLaunch, TerminalRoster, TerminalServing, TerminalSessionPorts,
    TerminalSessionServiceImpl, TmuxHost, TmuxListing, TmuxSession, SANDBOX_WRAPPER_KIND,
    TARGET_WRAPPER_KIND, TERMINAL_SESSION_SERVICE, TMUX_KIND, TMUX_NEW_KIND, TMUX_WRAPPER_KIND,
};
