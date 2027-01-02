//! A Claude Code turn that ends on a usage limit reaches the daemon as a status of its own, so the
//! work queue can mark the item (`#queue-truth` 8/12). The hook reports only a `StopFailure` whose
//! error is the account's limit; any other API error is no status, and the daemon reads the reset
//! time off the event's fields the report carries.
//!
//! PRD: `docs/ft/coder/1-WIP/PRD-2027-01-01-queue-truth-usage-limit.md`.
//!
//! FIXME(usage-limit): the payloads follow the `StopFailure` fields of the installed CLI (2.1.352);
//! replace them with a recorded one the first time a usage-limited turn is captured.

use pretty_assertions::assert_eq;
use tddy_tools::session_hook::{session_status_request, HookProtocol, SessionHookArgs};

const THE_SESSION: &str = "01900000-0000-7000-8000-0000000008a1";

fn the_hook() -> SessionHookArgs {
    SessionHookArgs {
        session: THE_SESSION.to_string(),
        daemon: "http://127.0.0.1:8899".to_string(),
        daemon_socket: None,
        os_user: "dev".to_string(),
        hook_token: "token-1".to_string(),
        event: "StopFailure".to_string(),
        await_answer: false,
        await_timeout_secs: tddy_tools::session_hook::DEFAULT_AWAIT_TIMEOUT_SECS,
        protocol: HookProtocol::Claude,
        orchestrator_guard: false,
        mcp_cache_dir: None,
    }
}

fn a_stop_failure(error: &str, details: &str) -> String {
    serde_json::json!({
        "hook_event_name": "StopFailure",
        "session_id": "conv-1",
        "error": error,
        "error_details": details,
    })
    .to_string()
}

#[test]
fn the_session_hook_reports_usage_limited() {
    // Given a turn that ended on the account's usage limit
    let stdin = a_stop_failure("rate_limit", "You've hit your usage limit · resets 15:00");

    // When
    let request = session_status_request(&the_hook(), &stdin).expect("a status report");

    // Then the daemon is told the session is usage-limited, with the event that says so
    assert_eq!(request.status, "UsageLimited");
    assert_eq!(request.hook_event_name, "StopFailure");
    assert_eq!(request.session_id, THE_SESSION);
    assert_eq!(
        request.hook_fields.get("error_details").map(String::as_str),
        Some("You've hit your usage limit · resets 15:00")
    );
}

#[test]
fn another_api_error_is_reported_as_no_status() {
    // Given a turn that ended on a server error
    let stdin = a_stop_failure("server_error", "Internal server error");

    // When / Then
    assert_eq!(session_status_request(&the_hook(), &stdin), None);
}

#[test]
fn the_event_named_by_the_hook_command_is_enough_when_the_payload_names_none() {
    // Given a payload without `hook_event_name`, from a hook installed with `--event StopFailure`
    let stdin = serde_json::json!({
        "error": "rate_limit",
        "error_details": "Usage limit reached",
    })
    .to_string();

    // When
    let request = session_status_request(&the_hook(), &stdin).expect("a status report");

    // Then
    assert_eq!(request.status, "UsageLimited");
}
