//! A claude-cli session's `PreToolUse` hook denies a Bash command that kills processes by pattern.
//!
//! On 2026-12-26 an agent's `pkill -f 'du -sk' -u mantasi` — BSD `pkill` reads the `-u mantasi`
//! after its pattern as two more patterns — SIGTERMed every agent on the host and Tddy Desktop's
//! spawn worker. Every session the daemon launches carries this hook, whatever repository it works in.

use tddy_tools::session_hook::{pre_tool_use_guard_decision, HookProtocol, SessionHookArgs};

fn the_catch_all_pre_tool_use_hook() -> SessionHookArgs {
    SessionHookArgs {
        session: "session-1".to_string(),
        daemon: "http://127.0.0.1:8899".to_string(),
        daemon_socket: None,
        os_user: "dev".to_string(),
        hook_token: "token-1".to_string(),
        event: "PreToolUse".to_string(),
        await_answer: false,
        await_timeout_secs: tddy_tools::session_hook::DEFAULT_AWAIT_TIMEOUT_SECS,
        protocol: HookProtocol::Claude,
        orchestrator_guard: false,
        mcp_cache_dir: None,
    }
}

fn a_bash_call(command: &str) -> String {
    serde_json::json!({
        "hook_event_name": "PreToolUse",
        "session_id": "claude-session",
        "tool_name": "Bash",
        "tool_input": { "command": command, "description": "Stop the scan" }
    })
    .to_string()
}

#[test]
fn the_incident_command_is_denied_with_the_reason() {
    // Given the command that SIGTERMed every agent on the host
    let stdin = a_bash_call("pkill -f 'du -sk' -u mantasi 2>/dev/null; ls");

    // When
    let decision =
        pre_tool_use_guard_decision(&the_catch_all_pre_tool_use_hook(), "PreToolUse", &stdin)
            .expect("the call is denied");

    // Then — in the shape Claude Code reads from a PreToolUse hook's stdout
    let decision: serde_json::Value = serde_json::from_str(&decision).unwrap();
    let output = &decision["hookSpecificOutput"];
    assert_eq!(output["hookEventName"], "PreToolUse");
    assert_eq!(output["permissionDecision"], "deny");
    let reason = output["permissionDecisionReason"].as_str().unwrap();
    assert!(
        reason.contains("pkill -f"),
        "the reason names what was refused: {reason}"
    );
}

#[test]
fn an_option_after_a_pgrep_pattern_is_denied() {
    let stdin = a_bash_call("pgrep 'du -sk' -u mantasi");

    let decision =
        pre_tool_use_guard_decision(&the_catch_all_pre_tool_use_hook(), "PreToolUse", &stdin)
            .expect("the call is denied");

    assert!(decision.contains("after its pattern"), "{decision}");
}

#[test]
fn listing_with_options_first_and_exact_kills_pass() {
    for command in [
        "pgrep -lf '/Users/dev/Code/repo/.worktrees/mine'",
        "pkill -x cad-viewer",
        "kill 4242",
    ] {
        assert_eq!(
            pre_tool_use_guard_decision(
                &the_catch_all_pre_tool_use_hook(),
                "PreToolUse",
                &a_bash_call(command)
            ),
            None,
            "`{command}` passes"
        );
    }
}

#[test]
fn only_the_catch_all_claude_pre_tool_use_hook_decides() {
    let stdin = a_bash_call("pkill -f node");
    let hook = the_catch_all_pre_tool_use_hook();

    // A later event about the same call decides nothing
    assert_eq!(
        pre_tool_use_guard_decision(&hook, "PostToolUse", &stdin),
        None
    );
    // Nor does the hook that waits for an orchestrator's answer
    let awaiting = SessionHookArgs {
        await_answer: true,
        ..the_catch_all_pre_tool_use_hook()
    };
    assert_eq!(
        pre_tool_use_guard_decision(&awaiting, "PreToolUse", &stdin),
        None
    );
    // Nor an agent that speaks another hook protocol
    let antigravity = SessionHookArgs {
        protocol: HookProtocol::Antigravity,
        ..the_catch_all_pre_tool_use_hook()
    };
    assert_eq!(
        pre_tool_use_guard_decision(&antigravity, "PreToolUse", &stdin),
        None
    );
}
