//! What Telegram says in a chat when a presenter gate asks the operator something.
//!
//! **Presenter stream**: [`telegram_elicitation_line_for_mode_changed`] gives the chat line for a
//! [`ModeChanged`] whose presenter [`AppMode`](tddy_service_interface::gen::app_mode_proto) requires user
//! input or approval: document review, markdown viewer, feature input, clarification
//! select/multi-select, and free-text input. Autonomous modes (`Running`, `Done`) get none.
//!
//! *Whether* a mode waits on the operator is not decided here: that is the core's rule,
//! `tddy_daemon_kernel::operator_channel::awaits_operator`, which the drawer indicator uses on
//! every daemon. This module's line exists for exactly the modes that rule names (pinned by
//! `mode_gate_tests`). The session list's `pending_elicitation` flag is read by
//! `tddy_session_activity::pending_elicitation`.

use tddy_service_interface::gen::app_mode_proto;
use tddy_service_interface::gen::ModeChanged;

/// Stable dedupe key for identical [`ModeChanged`] payloads (Telegram anti-spam).
pub fn elicitation_signature_for_mode_changed(mc: &ModeChanged) -> String {
    let mut out = String::from("mode_changed:v1:");
    let Some(ref mode) = mc.mode else {
        out.push_str("no_mode");
        log::debug!(
            target: "tddy_daemon::elicitation",
            "elicitation_signature_for_mode_changed: empty AppModeProto"
        );
        return out;
    };
    let Some(ref v) = mode.variant else {
        out.push_str("no_variant");
        log::debug!(
            target: "tddy_daemon::elicitation",
            "elicitation_signature_for_mode_changed: empty variant"
        );
        return out;
    };
    use app_mode_proto::Variant;
    match v {
        Variant::DocumentReview(d) => {
            out.push_str("document_review:");
            out.push_str(&d.content);
        }
        Variant::MarkdownViewer(d) => {
            out.push_str("markdown_viewer:");
            out.push_str(&d.content);
        }
        Variant::FeatureInput(_) => out.push_str("feature_input"),
        Variant::Running(_) => out.push_str("running"),
        Variant::Done(_) => out.push_str("done"),
        Variant::Select(s) => {
            out.push_str("select:");
            out.push_str(&s.question_index.to_string());
            out.push(':');
            out.push_str(&s.total_questions.to_string());
            out.push(':');
            if let Some(q) = s.question.as_ref() {
                out.push_str(&q.header);
                out.push('|');
                out.push_str(&q.question);
            }
        }
        Variant::MultiSelect(m) => {
            out.push_str("multi_select:");
            out.push_str(&m.question_index.to_string());
            out.push(':');
            out.push_str(&m.total_questions.to_string());
            out.push(':');
            if let Some(q) = m.question.as_ref() {
                out.push_str(&q.header);
                out.push('|');
                out.push_str(&q.question);
            }
        }
        Variant::TextInput(t) => {
            out.push_str("text_input:");
            out.push_str(&t.prompt);
        }
    }
    log::debug!(
        target: "tddy_daemon::elicitation",
        "elicitation_signature_for_mode_changed: len={} (prefix only in logs)",
        out.len()
    );
    out
}

/// Telegram line when the presenter signals user-input / approval elicitation.
///
/// Returns [`None`] for autonomous modes (`Running`, `Done`) so operators are not pinged while the
/// agent is running without a gate.
pub fn telegram_elicitation_line_for_mode_changed(
    session_label: &str,
    mc: &ModeChanged,
) -> Option<String> {
    let Some(ref mode) = mc.mode else {
        log::debug!(
            target: "tddy_daemon::elicitation",
            "telegram_elicitation_line_for_mode_changed: no AppModeProto"
        );
        return None;
    };
    let Some(ref v) = mode.variant else {
        log::debug!(
            target: "tddy_daemon::elicitation",
            "telegram_elicitation_line_for_mode_changed: no variant"
        );
        return None;
    };

    use app_mode_proto::Variant;
    let line = match v {
        Variant::DocumentReview(_) => format!(
            "Session {session_label}: approval needed — review the session document above, then use the buttons below (Approve / Reject / Refine), or the web / LiveKit UI."
        ),
        Variant::MarkdownViewer(_) => format!(
            "Session {session_label}: review the plan document. Use the buttons below (same as the terminal UI: Approve, Refine, Back)."
        ),
        Variant::FeatureInput(_) => format!(
            "Session {session_label}: describe the feature to implement.\n\
Send: /submit-feature {session_label} <your description>\n\
Or use the web / LiveKit UI."
        ),
        Variant::Select(_) => format!(
            "Session {session_label}: clarification — tap an option below, or use the web / LiveKit UI."
        ),
        Variant::MultiSelect(_) => format!(
            "Session {session_label}: clarification — send /answer-multi {session_label} with comma-separated indices (see message above), or use the web / LiveKit UI."
        ),
        Variant::TextInput(_) => format!(
            "Session {session_label}: send /answer-text {session_label} <your reply>, or use the web / LiveKit UI."
        ),
        Variant::Running(_) | Variant::Done(_) => {
            log::debug!(
                target: "tddy_daemon::elicitation",
                "telegram_elicitation_line_for_mode_changed: non-elicitation mode (running/done)"
            );
            return None;
        }
    };

    log::info!(
        target: "tddy_daemon::elicitation",
        "telegram_elicitation_line_for_mode_changed: session_label_len={} text_len={}",
        session_label.len(),
        line.len()
    );
    Some(line)
}

#[cfg(test)]
mod mode_gate_tests {
    use super::*;
    use rstest::rstest;
    use tddy_daemon_kernel::operator_channel::awaits_operator;
    use tddy_service_interface::gen::app_mode_proto::Variant;
    use tddy_service_interface::gen::{
        AppModeDocumentReview, AppModeDone, AppModeFeatureInput, AppModeMarkdownViewer,
        AppModeMultiSelect, AppModeProto, AppModeRunning, AppModeSelect, AppModeTextInput,
    };

    fn a_mode_change_to(variant: Variant) -> ModeChanged {
        ModeChanged {
            mode: Some(AppModeProto {
                variant: Some(variant),
            }),
        }
    }

    /// Telegram asks in a chat exactly when the core says the session waits on its operator: a
    /// line for a mode the core calls autonomous would ping a chat for nothing, and a missing line
    /// for a gate would leave the chat's elicitation queue waiting on a prompt it never showed.
    #[rstest]
    #[case::document_review(a_mode_change_to(Variant::DocumentReview(
        AppModeDocumentReview::default()
    )))]
    #[case::markdown_viewer(a_mode_change_to(Variant::MarkdownViewer(
        AppModeMarkdownViewer::default()
    )))]
    #[case::feature_input(a_mode_change_to(Variant::FeatureInput(AppModeFeatureInput::default())))]
    #[case::select(a_mode_change_to(Variant::Select(AppModeSelect::default())))]
    #[case::multi_select(a_mode_change_to(Variant::MultiSelect(AppModeMultiSelect::default())))]
    #[case::text_input(a_mode_change_to(Variant::TextInput(AppModeTextInput::default())))]
    #[case::running(a_mode_change_to(Variant::Running(AppModeRunning::default())))]
    #[case::done(a_mode_change_to(Variant::Done(AppModeDone::default())))]
    #[case::no_mode(ModeChanged { mode: None })]
    fn the_telegram_line_exists_exactly_for_the_modes_that_await_the_operator(
        #[case] mode_changed: ModeChanged,
    ) {
        // When
        let line = telegram_elicitation_line_for_mode_changed("my-feature-branch", &mode_changed);

        // Then
        assert_eq!(
            line.is_some(),
            awaits_operator(&mode_changed),
            "Telegram and the core disagree on {mode_changed:?}: line {line:?}"
        );
    }
}
