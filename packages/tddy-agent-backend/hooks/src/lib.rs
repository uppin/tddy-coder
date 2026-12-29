//! The hooks codec of `tddy-agent-backend`: the hook settings and commands every coding agent
//! is launched with, as pure values over text.
//!
//! What an agent's hooks say is a protocol, not a driver: the Claude, Antigravity, Muse and
//! Cursor settings builders and the remote hook command build JSON and shell text from
//! [`claude_hooks::HookCommandParams`] and run nothing. `tddy-agent-backend` re-exports this
//! library at its old paths, and a caller that only renders an agent's declared slots
//! (`tddy-coding-agent-specs`) depends on this part alone.

pub mod antigravity_hooks;
pub mod claude_hooks;
pub mod cursor_hooks;
pub mod muse_hooks;
pub mod remote_hook_command;

pub use antigravity_hooks::{
    antigravity_session_hooks_file, antigravity_session_overlay_dir,
    build_antigravity_hooks_settings, build_antigravity_hooks_settings_with_guard,
    ANTIGRAVITY_HOOKS_RELPATH, ANTIGRAVITY_HOOK_EVENTS, ANTIGRAVITY_OVERLAY_ROOT,
};
pub use claude_hooks::{
    build_claude_hooks_settings, HookCommandParams, AWAIT_CLIENT_MARGIN_SECS,
    CLAUDE_HOOK_TIMEOUT_MARGIN_SECS,
};
pub use cursor_hooks::build_cursor_hooks_settings;
pub use muse_hooks::build_muse_hooks_config_value;
pub use remote_hook_command::{
    remote_answering_hook_command, remote_hook_command, remote_hook_log_in,
    remote_messages_file_in, REMOTE_ANSWERS_DIR, REMOTE_HOOK_LOG, REMOTE_MESSAGES_FILE,
    REMOTE_MESSAGE_EVENT,
};
