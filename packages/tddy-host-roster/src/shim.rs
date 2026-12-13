//! The `tddy-tools` bash shim installed on a target beside the host's launch scripts
//! (#host-launch 4/5): the agent-facing `send` and `monitor` with the installed Tddy
//! Desktop's contract, over the target's hook log and worktree message file.

/// The shim's file name on a target: the `tddy-tools` the agent finds on its `PATH`.
pub const TDDY_TOOLS_SHIM_NAME: &str = "tddy-tools";

/// The shim script for one session, with its hook token, hook log and message file
/// baked in at install time. `send` accepts `--to`, `--host` and `--reply-to`, takes
/// the text as its last argument or `-` for stdin (at most 8 KiB), prints one JSON
/// line with `message_id`, `to_session_id` and `sent_at_unix_ms`, and exits non-zero
/// with the reason on stderr otherwise — the Desktop contract. `monitor` prints each
/// new line of the message file in order, streaming by default, once with `--once`.
/// Any other subcommand fails naming that it is not available on a target.
// TODO(n4): implement tddy_tools_shim
pub fn tddy_tools_shim(_hook_token: &str, _hook_log_path: &str, _messages_path: &str) -> String {
    todo!("n4: implement tddy_tools_shim")
}
