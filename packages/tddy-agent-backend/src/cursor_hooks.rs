//! Pure builder for the per-worktree `.cursor/hooks.json` configuration.
//!
//! The daemon calls [`build_cursor_hooks_settings`] during `start_cursor_cli_session` to produce
//! the JSON that Cursor Agent CLI reads from the worktree. Each installed hook event is wired to
//! `tddy-tools session-hook` with session id, daemon URL, os_user, and hook_token baked in.
//! Event names are read from stdin JSON (`hook_event_name`) by the hook binary.

use crate::claude_hooks::{daemon_socket_arg, shell_quote, HookCommandParams};

/// Cursor hooks wired for activity status and agent-activity reporting: the session lifecycle,
/// the prompt submit, the tool-call pair (`preToolUse` opens each call's row, `postToolUse`
/// closes it), the failure that fires *instead of* `postToolUse` (`postToolUseFailure`), and
/// the turn/session ends.
///
/// The shell, MCP, file-edit and response hooks (`beforeShellExecution`,
/// `afterShellExecution`, `beforeMCPExecution`, `afterMCPExecution`, `afterFileEdit`,
/// `afterAgentResponse`, …) stay uninstalled on purpose: each fires alongside the tool-use
/// pair for the same call — or carries no tool payload at all — so wiring one would
/// duplicate a row the pair already reports.
pub const CURSOR_HOOK_EVENTS: &[&str] = &[
    "sessionStart",
    "beforeSubmitPrompt",
    "preToolUse",
    "postToolUse",
    "postToolUseFailure",
    "stop",
    "sessionEnd",
];

/// Build the `.cursor/hooks.json` value for a cursor-cli worktree.
///
/// Returns a `serde_json::Value` with `version: 1` and a `hooks` object. The caller writes this
/// to `<worktree>/.cursor/hooks.json`.
pub fn build_cursor_hooks_settings(p: &HookCommandParams<'_>) -> serde_json::Value {
    let mut hooks_obj = serde_json::Map::new();
    for event in CURSOR_HOOK_EVENTS {
        let cmd = match p.remote_log {
            Some(log) => crate::remote_hook_command::remote_hook_command(event, p.hook_token, log),
            None => format!(
                "{} session-hook --session {} --daemon {}{} --os-user {} --hook-token {}",
                shell_quote(p.tddy_tools_path),
                p.session_id,
                p.daemon_url,
                daemon_socket_arg(p),
                p.os_user,
                p.hook_token,
            ),
        };
        hooks_obj.insert(
            (*event).to_string(),
            serde_json::json!([{ "command": cmd }]),
        );
    }

    serde_json::json!({
        "version": 1,
        "hooks": hooks_obj,
    })
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::claude_hooks::HookCommandParams;

    fn test_params() -> HookCommandParams<'static> {
        HookCommandParams {
            tddy_tools_path: "/usr/local/bin/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "sess-abc123",
            os_user: "alice",
            hook_token: "tok-xyz",
            daemon_socket: None,
            answer_wait_secs: 120,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        }
    }

    #[test]
    fn build_cursor_hooks_settings_emits_version_and_the_seven_installed_events() {
        // Given the lifecycle, prompt, tool-call and turn-end hooks tddy reports from —
        // `preToolUse` opens each tool call's row, `postToolUseFailure` closes a failed
        // one (it fires instead of `postToolUse`, never beside it), and the shell, MCP,
        // file-edit and response hooks stay uninstalled: each would duplicate a row the
        // tool-use pair already reports.
        let installed = [
            "sessionStart",
            "beforeSubmitPrompt",
            "preToolUse",
            "postToolUse",
            "postToolUseFailure",
            "stop",
            "sessionEnd",
        ];

        // When
        let value = build_cursor_hooks_settings(&test_params());

        // Then
        assert_eq!(value.get("version").and_then(|v| v.as_i64()), Some(1));
        let hooks = value["hooks"].as_object().expect("hooks object");
        assert_eq!(CURSOR_HOOK_EVENTS, &installed);
        for event in installed {
            assert!(hooks.contains_key(event), "missing event {event}");
        }
        assert_eq!(hooks.len(), installed.len());
    }

    #[test]
    fn each_cursor_hook_command_includes_session_hook_and_hook_token() {
        let value = build_cursor_hooks_settings(&test_params());
        let hooks = value["hooks"].as_object().unwrap();
        for (event_name, entries) in hooks {
            let cmd = entries[0]["command"]
                .as_str()
                .unwrap_or_else(|| panic!("{event_name}: command must be a string"));
            assert!(cmd.contains("session-hook"), "{event_name}: {cmd}");
            assert!(cmd.contains("--hook-token tok-xyz"), "{event_name}: {cmd}");
            assert!(
                !cmd.contains("--event"),
                "{event_name}: cursor hooks must not bake --event; got: {cmd}"
            );
        }
    }

    /// Cursor hands the `command` to a shell too, so the desktop install's spaced tools path must
    /// come out quoted here as well.
    #[test]
    fn cursor_hook_command_quotes_a_tools_path_containing_a_space() {
        // Given
        let params = HookCommandParams {
            tddy_tools_path: "/Users/dev/Applications/Tddy Desktop.app/Contents/MacOS/tddy-tools",
            ..test_params()
        };

        // When
        let value = build_cursor_hooks_settings(&params);

        // Then
        let hooks = value["hooks"].as_object().unwrap();
        for (event_name, entries) in hooks {
            let cmd = entries[0]["command"].as_str().unwrap();
            assert!(
                cmd.starts_with(
                    "'/Users/dev/Applications/Tddy Desktop.app/Contents/MacOS/tddy-tools' "
                ),
                "{event_name}: a tools path with a space must be shell-quoted; got: {cmd}"
            );
        }
    }
}
