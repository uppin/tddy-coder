//! The reserved terminal id, and the kind strings a `StartTerminalSessionRequest` names.

/// The terminal id of a session's main tool terminal.
pub const MAIN_TERMINAL_ID: &str = "main";

/// The wrapper kind `StartTerminalSessionRequest.wrappers` names for a tmux-wrapped agent.
pub const TMUX_WRAPPER_KIND: &str = "tmux";

/// The wrapper kind `StartTerminalSessionRequest.wrappers` names for a tab run in a jail of its own.
pub const SANDBOX_WRAPPER_KIND: &str = "sandbox";

/// The wrapper kind `StartTerminalSessionRequest.wrappers` names for a tab run on the session's
/// target.
pub const TARGET_WRAPPER_KIND: &str = "target";

/// The kind `StartTerminalSessionRequest.kind` names for a tmux terminal.
pub const TMUX_KIND: &str = "tmux";

/// The kind `StartTerminalSessionRequest.kind` names for a tmux terminal on a new tmux session.
pub const TMUX_NEW_KIND: &str = "tmux-new";
