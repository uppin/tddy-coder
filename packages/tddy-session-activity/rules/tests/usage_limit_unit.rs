//! Whether a failed turn stopped on a usage limit (`#queue-truth` 8/12).
//!
//! FIXME(usage-limit): the payloads below follow Claude Code's documented `StopFailure` fields; green
//! replaces them with a payload recorded from the installed CLI before implementing the rule.

use std::collections::HashMap;

use tddy_session_activity_rules::hook_status::hook_event_fields;
use tddy_session_activity_rules::usage_limit::{classify_stop, StopFailureKind};

fn an_event(json: &str) -> HashMap<String, String> {
    hook_event_fields(json)
}

#[test]
fn a_claude_stop_for_a_usage_limit_is_classified_with_its_reset_time() {
    let stop = an_event(
        r#"{"hook_event_name":"StopFailure","session_id":"s1","error":"rate_limit","error_message":"You've hit your usage limit · resets 15:00"}"#,
    );

    assert_eq!(
        classify_stop(&stop),
        Some(StopFailureKind::UsageLimited {
            resets_at: Some("15:00".to_string())
        })
    );
}

#[test]
fn a_usage_limit_without_a_reset_time_is_still_a_usage_limit() {
    let stop = an_event(
        r#"{"hook_event_name":"StopFailure","session_id":"s1","error":"rate_limit","error_message":"Usage limit reached"}"#,
    );

    assert_eq!(
        classify_stop(&stop),
        Some(StopFailureKind::UsageLimited { resets_at: None })
    );
}

#[test]
fn another_api_error_is_not_a_usage_limit() {
    let stop = an_event(
        r#"{"hook_event_name":"StopFailure","session_id":"s1","error":"server_error","error_message":"Internal server error"}"#,
    );

    assert_eq!(
        classify_stop(&stop),
        Some(StopFailureKind::Other {
            reason: "Internal server error".to_string()
        })
    );
}

#[test]
fn an_ordinary_stop_is_not_a_failure() {
    assert_eq!(
        classify_stop(&an_event(
            r#"{"hook_event_name":"Stop","session_id":"s1"}"#
        )),
        None
    );
}
