//! The `tddy-tools` bash shim installed on a target beside the host's launch scripts
//! (#host-launch 4/5): the agent-facing `send` and `monitor` with the installed Tddy
//! Desktop's contract, over the target's hook log and worktree message file.

/// The shim's file name on a target: the `tddy-tools` the agent finds on its `PATH`.
pub const TDDY_TOOLS_SHIM_NAME: &str = "tddy-tools";

/// The directory a session's shim is installed into, inside its own worktree: per
/// session, not shared, because the shim carries that session's hook token and log
/// paths baked in and two sessions share a target.
pub fn shim_dir_in_worktree(worktree: &std::path::Path) -> std::path::PathBuf {
    worktree.join(".tddy").join("bin")
}

/// The shim script for one session, with its hook token, hook log and message file
/// baked in at install time. `send` accepts `--to`, `--host` and `--reply-to`, takes
/// the text as its last argument or `-` for stdin (at most 8 KiB), prints one JSON
/// line with `message_id`, `to_session_id` and `sent_at_unix_ms` (whole-second resolution: POSIX `date`;
/// the daemon stamps the message's own time in milliseconds on receipt), and exits non-zero
/// with the reason on stderr otherwise — the Desktop contract. `monitor` prints each
/// new line of the message file in order, streaming by default, once with `--once`.
/// Any other subcommand fails naming that it is not available on a target.
pub fn tddy_tools_shim(hook_token: &str, hook_log_path: &str, messages_path: &str) -> String {
    const SCRIPT: &str = include_str!("shim_script.sh");
    SCRIPT
        .replace(
            "__TDDY_SHIM_HOOK_TOKEN__",
            &tddy_ssh_key_login_run::shell_single_quote(hook_token),
        )
        .replace(
            "__TDDY_SHIM_HOOK_LOG__",
            &tddy_ssh_key_login_run::shell_single_quote(hook_log_path),
        )
        .replace(
            "__TDDY_SHIM_MESSAGES_FILE__",
            &tddy_ssh_key_login_run::shell_single_quote(messages_path),
        )
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_rendered_shim_names_no_placeholder() {
        let script = tddy_tools_shim("tok", "/w/.tddy/hooks.log", "/w/.tddy/messages.jsonl");

        assert!(
            !script.contains("__TDDY_SHIM_"),
            "every baked value is substituted: {script}"
        );
    }

    #[test]
    fn a_token_with_a_quote_stays_one_shell_word() {
        let script = tddy_tools_shim("to'k", "/w/.tddy/hooks.log", "/w/.tddy/messages.jsonl");

        assert!(
            script.contains("TDDY_HOOK_TOKEN='to'\"'\"'k'"),
            "the token is single-quoted: {script}"
        );
    }

    #[test]
    fn the_shim_dir_is_per_session_inside_its_worktree() {
        assert_eq!(
            shim_dir_in_worktree(std::path::Path::new("/home/coder/tree")),
            std::path::PathBuf::from("/home/coder/tree/.tddy/bin")
        );
    }
}
