//! Telegram asks in a chat exactly when the core says the session waits on its operator: the
//! chat-side line rule and the kernel's operator-channel gate cannot drift apart.
//!
//! Moved here from `tddy-telegram`'s elicitation unit tests with the kernel config move
//! (`#flat-ports` p2): the test crosses both rules, and this crate is the one that keeps their
//! edges — `tddy-telegram` reads the config library and the api, not the kernel.

use rstest::rstest;
use tddy_daemon_kernel_api::api::operator_channel::awaits_operator;
use tddy_service_interface::gen::app_mode_proto::Variant;
use tddy_service_interface::gen::{
    AppModeDocumentReview, AppModeDone, AppModeFeatureInput, AppModeMarkdownViewer,
    AppModeMultiSelect, AppModeProto, AppModeRunning, AppModeSelect, AppModeTextInput, ModeChanged,
};
use tddy_telegram_control::elicitation::telegram_elicitation_line_for_mode_changed;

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
