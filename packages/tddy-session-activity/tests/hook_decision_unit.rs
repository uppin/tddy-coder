//! The gate the wait's outcome holds in front of Claude's decision encoding (moved to the crate's
//! interface), pinned through the implementation's re-export so every old path keeps resolving.

use pretty_assertions::assert_eq;
use tddy_service_interface::proto::activity::{AwaitQuestionAnswerResponse, AwaitQuestionOutcome};
use tddy_session_activity::hook_decision::{permission_decision_json, question_decision_json};

fn answered(option_id: &str, message: &str) -> AwaitQuestionAnswerResponse {
    AwaitQuestionAnswerResponse {
        outcome: AwaitQuestionOutcome::Answered as i32,
        option_id: option_id.to_string(),
        message: message.to_string(),
        ..Default::default()
    }
}

#[test]
fn an_allow_once_answer_is_claudes_allow_decision() {
    // When
    let decision = permission_decision_json(&answered("allow_once", ""), None);

    // Then
    assert_eq!(
        decision.map(|json| serde_json::from_str::<serde_json::Value>(&json).unwrap()),
        Some(serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {"behavior": "allow"}
            }
        }))
    );
}

#[test]
fn a_reject_answer_is_claudes_deny_decision_with_its_message() {
    // When
    let decision = permission_decision_json(&answered("reject_once", "not on prod"), None);

    // Then
    assert_eq!(
        decision.map(|json| serde_json::from_str::<serde_json::Value>(&json).unwrap()),
        Some(serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": {"behavior": "deny", "message": "not on prod"}
            }
        }))
    );
}

#[test]
fn no_orchestrator_is_no_decision() {
    // Given
    let answer = AwaitQuestionAnswerResponse {
        outcome: AwaitQuestionOutcome::NoOrchestrator as i32,
        ..Default::default()
    };

    // When / Then
    assert_eq!(permission_decision_json(&answer, None), None);
}

/// The encoding itself is pinned by `tests/question_decision_unit.rs`; this pins the gate on
/// the wait's outcome in front of it.
#[test]
fn a_question_wait_nobody_answered_hands_nothing_to_claude() {
    // Given the wait timed out, even with an answer recorded
    let tool_input = serde_json::json!({"questions": [{"question": "Which language?"}]});
    let answer = AwaitQuestionAnswerResponse {
        outcome: AwaitQuestionOutcome::TimedOut as i32,
        answers: vec![tddy_service_interface::proto::activity::QuestionAnswer {
            question_index: 0,
            selected: vec!["Rust".to_string()],
            ..Default::default()
        }],
        ..Default::default()
    };

    // When / Then Claude shows its own dialog
    assert_eq!(question_decision_json(&answer, &tool_input), None);
}
