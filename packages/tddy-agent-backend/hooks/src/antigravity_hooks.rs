//! Pure builder and path helpers for an Antigravity CLI (`agy`) session's overlay hooks.
//!
//! Each session's hooks live under `<workdir>/.tddy/agy/<session_id>/.agents/hooks.json` and the
//! overlay directory `<workdir>/.tddy/agy/<session_id>` is passed with `--add-dir`. Placing the
//! overlay inside `<workdir>/.tddy/agy/` keeps `<workdir>` sorting first in `agy`'s alphabetical
//! `workspacePaths` list so `cwd` stays in `<workdir>`.

use std::path::{Path, PathBuf};

use crate::claude_hooks::HookCommandParams;

/// Root directory under `<workdir>` holding per-session Antigravity overlays.
pub const ANTIGRAVITY_OVERLAY_ROOT: &str = ".tddy/agy";

/// Relative path of the `hooks.json` file inside a session's Antigravity overlay directory.
pub const ANTIGRAVITY_HOOKS_RELPATH: &str = ".agents/hooks.json";

/// Antigravity lifecycle hook events wired to `tddy-tools session-hook --protocol antigravity`.
pub const ANTIGRAVITY_HOOK_EVENTS: &[&str] = &["SessionStart", "PreToolUse", "PostToolUse", "Stop"];

/// Per-session Antigravity overlay directory under `workdir`, passed via `--add-dir`.
#[must_use]
pub fn antigravity_session_overlay_dir(workdir: &Path, session_id: &str) -> PathBuf {
    workdir.join(ANTIGRAVITY_OVERLAY_ROOT).join(session_id)
}

/// Per-session Antigravity `hooks.json` file inside `workdir`'s overlay directory.
#[must_use]
pub fn antigravity_session_hooks_file(workdir: &Path, session_id: &str) -> PathBuf {
    antigravity_session_overlay_dir(workdir, session_id).join(ANTIGRAVITY_HOOKS_RELPATH)
}

/// Build an Antigravity CLI session's `.agents/hooks.json` payload.
#[must_use]
pub fn build_antigravity_hooks_settings(p: &HookCommandParams<'_>) -> serde_json::Value {
    let mut hooks_obj = serde_json::Map::new();
    for event in ANTIGRAVITY_HOOK_EVENTS {
        let cmd = build_antigravity_hook_command(p, event);
        hooks_obj.insert(
            (*event).to_string(),
            serde_json::json!([{
                "matcher": "",
                "hooks": [{
                    "type": "command",
                    "command": cmd,
                }]
            }]),
        );
    }
    serde_json::json!({ "hooks": hooks_obj })
}

fn build_antigravity_hook_command(p: &HookCommandParams<'_>, event: &str) -> String {
    let mut cmd = String::new();
    for (name, value) in p.route_env {
        cmd.push_str(name);
        cmd.push('=');
        cmd.push_str(&shell_arg(value));
        cmd.push(' ');
    }
    cmd.push_str(&format!(
        "{} session-hook --protocol antigravity --session {} --daemon {} --os-user {} --hook-token {} --event {}",
        shell_arg(p.tddy_tools_path),
        shell_arg(p.session_id),
        shell_arg(p.daemon_url),
        shell_arg(p.os_user),
        shell_arg(p.hook_token),
        event,
    ));
    if let Some(socket) = p.daemon_socket {
        cmd.push_str(" --daemon-socket ");
        cmd.push_str(&shell_arg(socket));
    }
    if let Some(log) = p.remote_log {
        cmd.push_str(" --remote-log ");
        cmd.push_str(&shell_arg(log));
    }
    cmd
}

/// Keep plain path/flag characters unquoted and shell-quote values with spaces or metacharacters.
fn shell_arg(arg: &str) -> String {
    if !arg.is_empty()
        && arg.chars().all(|c| {
            c.is_ascii_alphanumeric() || matches!(c, '/' | '.' | '_' | '-' | ':' | '+' | '@')
        })
    {
        arg.to_string()
    } else {
        crate::claude_hooks::shell_quote(arg)
    }
}

/// Build an Antigravity CLI session's `.agents/hooks.json` payload, wiring `--orchestrator-guard`
/// onto `PreToolUse` when `orchestrator_guard` is true.
#[must_use]
pub fn build_antigravity_hooks_settings_with_guard(
    p: &HookCommandParams<'_>,
    orchestrator_guard: bool,
) -> serde_json::Value {
    let mut settings = build_antigravity_hooks_settings(p);
    if orchestrator_guard {
        if let Some(slot) = settings.pointer_mut("/hooks/PreToolUse/0/hooks/0/command") {
            if let Some(command) = slot.as_str().map(str::to_string) {
                *slot = serde_json::Value::String(format!("{command} --orchestrator-guard"));
            }
        }
    }
    settings
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn antigravity_session_overlay_dir_and_hooks_file_paths() {
        // Given
        let workdir = Path::new("/repo/worktree");

        // When
        let overlay = antigravity_session_overlay_dir(workdir, "sess-1");
        let hooks = antigravity_session_hooks_file(workdir, "sess-1");

        // Then
        assert_eq!(overlay, PathBuf::from("/repo/worktree/.tddy/agy/sess-1"));
        assert_eq!(
            hooks,
            PathBuf::from("/repo/worktree/.tddy/agy/sess-1/.agents/hooks.json")
        );
    }

    #[test]
    fn build_antigravity_hooks_settings_emits_all_four_events_with_protocol_and_optional_flags() {
        // Given
        let route_env = vec![("FOO".to_string(), "bar".to_string())];
        let params = HookCommandParams {
            tddy_tools_path: "/opt/tddy/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "sess-1",
            os_user: "ada",
            hook_token: "tok-agy",
            daemon_socket: Some("/tmp/agent.sock"),
            answer_wait_secs: 120,
            remote_log: Some("/tmp/hook.log"),
            route_env: &route_env,
            orchestrator_guard: false,
        };

        // When
        let settings = build_antigravity_hooks_settings(&params);

        // Then
        for event in ANTIGRAVITY_HOOK_EVENTS {
            let cmd = settings["hooks"][event][0]["hooks"][0]["command"]
                .as_str()
                .unwrap_or_else(|| panic!("missing command for {event}: {settings}"));
            assert!(cmd.contains("/opt/tddy/tddy-tools session-hook"), "{cmd}");
            for flag in [
                "--protocol antigravity",
                "--session sess-1",
                "--daemon http://127.0.0.1:8899",
                "--os-user ada",
                "--hook-token tok-agy",
                &format!("--event {event}"),
                "--daemon-socket /tmp/agent.sock",
                "--remote-log /tmp/hook.log",
                "FOO=bar",
            ] {
                assert!(cmd.contains(flag), "{event} missing {flag:?}: {cmd}");
            }
        }
    }

    #[test]
    fn build_antigravity_hooks_settings_with_guard_toggles_orchestrator_guard_on_pre_tool_use() {
        // Given
        let params = HookCommandParams {
            tddy_tools_path: "/opt/tddy/tddy-tools",
            daemon_url: "http://127.0.0.1:8899",
            session_id: "sess-orch-1",
            os_user: "ada",
            hook_token: "tok-agy",
            daemon_socket: None,
            answer_wait_secs: 120,
            remote_log: None,
            route_env: &[],
            orchestrator_guard: false,
        };

        // When
        let guarded = build_antigravity_hooks_settings_with_guard(&params, true);
        let unguarded = build_antigravity_hooks_settings_with_guard(&params, false);

        // Then `PreToolUse` carries `--orchestrator-guard` iff enabled, and other events omit it
        let pre_guarded = guarded["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap_or_else(|| panic!("missing guarded PreToolUse command: {guarded}"));
        assert!(
            pre_guarded.contains("--protocol antigravity")
                && pre_guarded.contains("--orchestrator-guard"),
            "guarded PreToolUse missing `--protocol antigravity --orchestrator-guard`: {pre_guarded}"
        );
        for event in ["SessionStart", "PostToolUse", "Stop"] {
            let cmd = guarded["hooks"][event][0]["hooks"][0]["command"]
                .as_str()
                .unwrap_or_else(|| panic!("missing guarded {event} command: {guarded}"));
            assert!(
                !cmd.contains("--orchestrator-guard"),
                "{event} must not carry `--orchestrator-guard`: {cmd}"
            );
        }

        let pre_unguarded = unguarded["hooks"]["PreToolUse"][0]["hooks"][0]["command"]
            .as_str()
            .unwrap_or_else(|| panic!("missing unguarded PreToolUse command: {unguarded}"));
        assert!(
            pre_unguarded.contains("--protocol antigravity")
                && !pre_unguarded.contains("--orchestrator-guard"),
            "unguarded PreToolUse must have `--protocol antigravity` without `--orchestrator-guard`: {pre_unguarded}"
        );
    }
}
