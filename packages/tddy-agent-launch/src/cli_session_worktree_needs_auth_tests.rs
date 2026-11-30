//! A remote cut stopped on a credential prompt ends the start FAILED_PRECONDITION and tells the
//! stream `needs_authentication` first (n20).
//!
//! Changeset: docs/dev/1-WIP/2026-11-30-remote-call-needs-authentication.md

use pretty_assertions::assert_eq;
use tddy_core::worktree::RemoteCheckoutError;
use tddy_remote_shell::{AuthPromptKind, RemoteShellError, ShellAddress};
use tddy_service::proto::session::start_session_event::Event;
use tddy_service::proto::session::StartNeedsAuthentication;
use tddy_session_files::attachment_progress::AttachmentProgressSink;

use super::remote_checkout_failed;

const THE_EXTERNAL_AUTH_PAGE: &str = "https://coder.example.com/external-auth/github";

fn a_clone_stopped_on_coders_external_auth() -> RemoteCheckoutError {
    RemoteCheckoutError::Shell(RemoteShellError::NeedsAuthentication {
        address: ShellAddress::new("coder", "ada/remote-big"),
        kind: AuthPromptKind::CoderExternalAuth,
        url: Some(THE_EXTERNAL_AUTH_PAGE.to_string()),
    })
}

#[test]
fn a_cut_stopped_on_a_credential_prompt_fails_its_precondition_telling_the_operator_what_to_do() {
    // Given a start's stream, and a cut whose clone stopped on Coder's external auth
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let progress = AttachmentProgressSink::streaming(tx);

    // When the cut's failure becomes the start's
    let status = remote_checkout_failed(&progress, &a_clone_stopped_on_coders_external_auth());

    // Then the start fails FAILED_PRECONDITION naming the host, the page and what to do there
    assert_eq!(
        status.code,
        tddy_rpc::Code::FailedPrecondition,
        "{status:?}"
    );
    for words in [
        "ada/remote-big",
        THE_EXTERNAL_AUTH_PAGE,
        AuthPromptKind::CoderExternalAuth.advice(),
    ] {
        assert!(
            status.message.contains(words),
            "{words}: {}",
            status.message
        );
    }
    // And the stream was told the prompt first, so the start's record keeps its kind and url
    let told: Vec<_> = std::iter::from_fn(|| rx.try_recv().ok())
        .filter_map(|item| match item.expect("an event").event {
            Some(Event::NeedsAuthentication(needs)) => Some(needs),
            _ => None,
        })
        .collect();
    assert_eq!(
        told,
        vec![StartNeedsAuthentication {
            host: "coder target ada/remote-big".to_string(),
            kind: "coder_external_auth".to_string(),
            url: THE_EXTERNAL_AUTH_PAGE.to_string(),
            advice: AuthPromptKind::CoderExternalAuth.advice().to_string(),
        }]
    );
}

#[test]
fn any_other_failed_cut_stays_internal_and_tells_no_prompt() {
    // Given
    let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel();
    let progress = AttachmentProgressSink::streaming(tx);
    let error = RemoteCheckoutError::Fetch("fatal: unable to connect to github.com".to_string());

    // When
    let status = remote_checkout_failed(&progress, &error);

    // Then
    assert_eq!(status.code, tddy_rpc::Code::Internal, "{status:?}");
    assert!(std::iter::from_fn(|| rx.try_recv().ok()).next().is_none());
}
