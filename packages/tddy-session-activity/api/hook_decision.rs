//! Claude Code's decision for a hook that waited for an orchestrator's answer: what the hook prints
//! as its only output, built from the `AwaitQuestionAnswer` response.
//!
//! It lives in the interface, because two hook paths print it: the local
//! `tddy-tools session-hook --await-answer`, and a target session's hook-log follower, which writes
//! it into the answer file the hook on the target waits for (`#target-parity` 1/7). Only daemon-side
//! crates reach a target's shell, and `tddy-tools` already depends on this interface.

use tddy_service_interface::proto::activity::{
    AwaitQuestionAnswerResponse, AwaitQuestionOutcome, QuestionAnswer,
};

/// Claude Code's `PermissionRequest` decision for `answer`
/// (<https://code.claude.com/docs/en/hooks> § PermissionRequest decision control):
///
/// - `allow_once` → `{"hookSpecificOutput":{"hookEventName":"PermissionRequest","decision":{"behavior":"allow"}}}`;
/// - `allow_always` → the same, with `"updatedPermissions"` set to Claude's `permission_suggestions`;
/// - a `reject_*` option → `"behavior":"deny"` with `"message"`;
/// - `cancelled`, `TIMED_OUT`, `NO_ORCHESTRATOR`, an unknown option → `None`: nothing is printed,
///   and Claude's own prompt follows.
#[must_use]
pub fn permission_decision_json(
    answer: &AwaitQuestionAnswerResponse,
    permission_suggestions: Option<&serde_json::Value>,
) -> Option<String> {
    if AwaitQuestionOutcome::try_from(answer.outcome) != Ok(AwaitQuestionOutcome::Answered)
        || answer.cancelled
    {
        return None;
    }
    let decision = match answer.option_id.as_str() {
        "allow_once" => serde_json::json!({ "behavior": "allow" }),
        "allow_always" => match permission_suggestions {
            Some(suggestions) => {
                serde_json::json!({ "behavior": "allow", "updatedPermissions": suggestions })
            }
            None => serde_json::json!({ "behavior": "allow" }),
        },
        option if option.starts_with("reject_") => {
            serde_json::json!({ "behavior": "deny", "message": answer.message })
        }
        _ => return None,
    };
    Some(
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PermissionRequest",
                "decision": decision,
            }
        })
        .to_string(),
    )
}

/// Claude Code's `PreToolUse` decision handing the orchestrator's answers to an `AskUserQuestion`
/// over: `permissionDecision: "allow"` with `updatedInput` — the call's own `tool_input` with an
/// `answers` map (question text → the chosen labels joined with `", "`, then `other`). `None` when
/// the wait was not answered or nothing can be handed over; Claude then shows its own dialog.
#[must_use]
pub fn question_decision_json(
    answer: &AwaitQuestionAnswerResponse,
    tool_input: &serde_json::Value,
) -> Option<String> {
    question_decision_json_for("PreToolUse", answer, tool_input)
}

/// [`question_decision_json`] for the hook `hook_event_name` that holds the question: Claude reads a
/// decision only in its own hook's shape.
///
/// A question is held by the waiting `PreToolUse` hook first; when that hold ends unanswered,
/// Claude fires `PermissionRequest` for the same call, whose waiting hook holds it again. Its
/// decision is `{"behavior": "allow", "updatedInput": …}` — the same input with `answers`, which
/// runs the tool as if the person had answered. Any other event hands nothing over.
#[must_use]
pub fn question_decision_json_for(
    hook_event_name: &str,
    answer: &AwaitQuestionAnswerResponse,
    tool_input: &serde_json::Value,
) -> Option<String> {
    if AwaitQuestionOutcome::try_from(answer.outcome) != Ok(AwaitQuestionOutcome::Answered) {
        return None;
    }
    match hook_event_name {
        "PreToolUse" => encode_question_decision(tool_input, &answer.answers),
        "PermissionRequest" => {
            let updated_input = answered_input(tool_input, &answer.answers)?;
            Some(
                serde_json::json!({
                    "hookSpecificOutput": {
                        "hookEventName": "PermissionRequest",
                        "decision": {
                            "behavior": "allow",
                            "updatedInput": updated_input,
                        },
                    }
                })
                .to_string(),
            )
        }
        _ => None,
    }
}

/// The decision JSON that hands `answers` to Claude for the call whose input is `tool_input`, or
/// `None` when nothing can be handed over: `answers` is empty, `tool_input` has no `questions`, or
/// an answer names a question index it does not have. `None` prints nothing, and Claude shows its
/// own dialog.
///
/// Verified against Claude Code 2.1.312 (2026-10-28), interactively (`claude -p` offers no
/// `AskUserQuestion`): a `PreToolUse` hook's `permissionDecision: "allow"` with `updatedInput` —
/// the tool's input with an `answers` map — makes Claude skip the dialog and run the tool as if the
/// person had answered.
///
/// - `updatedInput` replaces the whole input, so `questions` is the call's own, unchanged.
/// - An answer string is the chosen labels joined with `", "` (Claude's schema: multi-select answers
///   are comma-separated), then `other` when given. An `other` alone is the text itself.
/// - A question the answers leave out is absent from `answers`; Claude then asks it.
#[must_use]
pub fn encode_question_decision(
    tool_input: &serde_json::Value,
    answers: &[QuestionAnswer],
) -> Option<String> {
    let updated_input = answered_input(tool_input, answers)?;
    Some(
        serde_json::json!({
            "hookSpecificOutput": {
                "hookEventName": "PreToolUse",
                "permissionDecision": "allow",
                "updatedInput": updated_input,
            }
        })
        .to_string(),
    )
}

/// `tool_input` with the `answers` map Claude reads (see [`encode_question_decision`]), or `None`
/// when nothing can be handed over.
fn answered_input(
    tool_input: &serde_json::Value,
    answers: &[QuestionAnswer],
) -> Option<serde_json::Map<String, serde_json::Value>> {
    if answers.is_empty() {
        return None;
    }
    let questions = tool_input.get("questions")?.as_array()?;
    let mut by_question = serde_json::Map::new();
    for answer in answers {
        let question = questions.get(answer.question_index as usize)?;
        let text = question.get("question")?.as_str()?;
        let free_text = answer.other.as_deref().filter(|text| !text.is_empty());
        let parts: Vec<&str> = answer
            .selected
            .iter()
            .map(String::as_str)
            .chain(free_text)
            .collect();
        by_question.insert(
            text.to_string(),
            serde_json::Value::String(parts.join(", ")),
        );
    }
    let mut updated_input = tool_input.as_object()?.clone();
    updated_input.insert(
        "answers".to_string(),
        serde_json::Value::Object(by_question),
    );
    Some(updated_input)
}
