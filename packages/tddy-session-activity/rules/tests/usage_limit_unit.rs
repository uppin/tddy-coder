//! Whether a failed turn stopped on a usage limit (`#queue-truth` 8/12).
//!
//! FIXME(usage-limit): a real usage-limited payload could not be recorded on the build host (it needs
//! an account at its limit). The field names (`error`, `error_details`, `error_message`,
//! `last_assistant_message`) and the limit phrases are the ones in the installed CLI (2.1.352); replace
//! these fixtures with a recorded payload the first time one is captured.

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
        classify_stop(&an_event(r#"{"hook_event_name":"Stop","session_id":"s1"}"#)),
        None
    );
}

#[test]
fn the_limit_is_read_from_the_agents_last_words_when_no_details_come() {
    let stop = an_event(
        r#"{"hook_event_name":"StopFailure","session_id":"s1","error":"rate_limit","last_assistant_message":"You've hit your limit · resets 3pm (Europe/Vilnius)"}"#,
    );

    assert_eq!(
        classify_stop(&stop),
        Some(StopFailureKind::UsageLimited {
            resets_at: Some("3pm (Europe/Vilnius)".to_string())
        })
    );
}

#[test]
fn the_server_throttling_requests_is_not_the_accounts_usage_limit() {
    let stop = an_event(
        r#"{"hook_event_name":"StopFailure","session_id":"s1","error":"rate_limit","error_details":"Server is temporarily limiting requests (not your usage limit)"}"#,
    );

    assert_eq!(
        classify_stop(&stop),
        Some(StopFailureKind::Other {
            reason: "Server is temporarily limiting requests (not your usage limit)".to_string()
        })
    );
}

#[test]
fn a_usage_limit_phrase_under_another_error_is_not_a_usage_limit() {
    let stop = an_event(
        r#"{"hook_event_name":"StopFailure","session_id":"s1","error":"server_error","error_details":"usage limit"}"#,
    );

    assert_eq!(
        classify_stop(&stop),
        Some(StopFailureKind::Other {
            reason: "usage limit".to_string()
        })
    );
}
