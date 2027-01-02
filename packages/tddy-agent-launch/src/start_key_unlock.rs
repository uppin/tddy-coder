//! A session start that needs an SSH key unlocked asks for its passphrase as **part of the start**
//! (n125): the wait is a start step naming the key (`STEP_KEY_UNLOCK`), it is logged when the
//! prompt is raised, it ends at once when the start is cancelled, and it never outlives the start's
//! deadline — an unanswered prompt ends [`KEY_PROMPT_MARGIN`] before it, so the start fails naming
//! the key rather than "no step was running".
//!
//! [`StartKeyAsker`] wraps the asker a start was given (the daemon's askpass endpoint) and is what
//! the start's [`tddy_ssh_key_api::api::KeyPrompting::AskOperator`] asks through. Only a prompt that is
//! actually raised becomes a step: a key that opens on its own, or is already in the agent, asks
//! nobody and reports nothing.
//!
//! Feature: docs/ft/daemon/target-session-ssh-key.md (§ Unlocking a locked key)

use std::time::Duration;

use async_trait::async_trait;
use tddy_service_interface::proto::session::start_phase::Step as StartStep;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_ssh_key_api::api::{AskpassOutcome, OperatorPassphrase, PassphraseRequest, PromptWait};
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

/// How long before the start's deadline a passphrase prompt stops waiting: time for the refusal
/// naming the key to travel back before the deadline fires.
pub const KEY_PROMPT_MARGIN: Duration = Duration::from_secs(30);

/// What bounds a running start: its cancellation token and the instant its deadline expires.
#[derive(Clone, Copy)]
pub(crate) struct StartBounds<'a> {
    pub(crate) cancel: &'a CancellationToken,
    pub(crate) expires_at: Instant,
}

/// The asker a session start's key prompts go through: `inner` asks the operator; this makes the
/// wait a step of the start reported to `progress`, ends it when `cancel` fires, and bounds it so
/// it ends [`KEY_PROMPT_MARGIN`] before `expires_at`, the start's deadline.
pub struct StartKeyAsker<'a> {
    inner: &'a dyn OperatorPassphrase,
    progress: &'a AttachmentProgressSink,
    cancel: &'a CancellationToken,
    expires_at: Instant,
}

impl<'a> StartKeyAsker<'a> {
    /// The asker of a start whose progress goes to `progress`, cancelled by `cancel`, whose deadline
    /// is `expires_at`; `inner` raises the prompts.
    #[must_use]
    pub fn new(
        inner: &'a dyn OperatorPassphrase,
        progress: &'a AttachmentProgressSink,
        cancel: &'a CancellationToken,
        expires_at: Instant,
    ) -> Self {
        Self {
            inner,
            progress,
            cancel,
            expires_at,
        }
    }
}

#[async_trait]
impl OperatorPassphrase for StartKeyAsker<'_> {
    async fn ask(&self, request: PassphraseRequest<'_>) -> AskpassOutcome {
        let detail = format!("waiting for the passphrase of {}", request.subject);
        let Some(left) = self
            .expires_at
            .saturating_duration_since(Instant::now())
            .checked_sub(KEY_PROMPT_MARGIN)
            .filter(|left| !left.is_zero())
        else {
            // No time left to wait in: ask nobody, so no prompt is raised that nobody could
            // answer before the start gives up.
            log::info!(
                "start does not wait for the passphrase of {}: its deadline is too close",
                request.subject
            );
            return AskpassOutcome::Expired;
        };
        log::info!(
            "start waits for the passphrase of {}, asked of {}",
            request.subject,
            request.operator
        );
        self.progress
            .begin_phase_about(StartStep::KeyUnlock, &detail);
        let bounded = PassphraseRequest {
            wait: PromptWait::Within(request.wait.ttl().min(left)),
            ..request
        };
        // Dropping the inner ask when the start is cancelled is what withdraws its prompt.
        let outcome = tokio::select! {
            outcome = self.inner.ask(bounded) => outcome,
            () = self.cancel.cancelled() => {
                return AskpassOutcome::Refused("the session start was cancelled".to_string());
            }
        };
        if matches!(outcome, AskpassOutcome::Answer(_)) {
            self.progress.end_phase(StartStep::KeyUnlock);
        }
        outcome
    }
}
