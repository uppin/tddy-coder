//! A session start on a daemon whose credential vault is **locked** asks the session's owner for
//! the vault passphrase as part of the start (`#vault-prompt` 3/5), the way it asks for a locked
//! SSH key ([`crate::start_key_unlock`]): the wait is a start step (`STEP_VAULT_UNLOCK`) naming
//! the vault's owner and the daemon, it ends at once when the start is cancelled, and it never
//! outlives the start's deadline — an unanswered prompt ends
//! [`crate::start_key_unlock::KEY_PROMPT_MARGIN`] before it.
//!
//! The gate runs once, before the start dispatches to its session type, so every later vault read
//! in the start (a Coder target's credentials, the provider route, the acting identity) finds the
//! vault open. An open vault asks nobody and reports nothing; an uninitialized one fails the start
//! without a prompt.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md

use async_trait::async_trait;
use tddy_accounts::{
    settle_vault, VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout,
    VaultPrompting,
};
use tddy_credentials_api::api::{CredentialVaults, UnlockGate};
use tddy_rpc::Status;
use tddy_service_interface::proto::session::start_phase::Step as StartStep;
use tddy_service_interface::proto::session::StartSessionRequest;
use tddy_session_files_api::api::attachment_progress::AttachmentProgressSink;
use tddy_ssh_key::AskpassOutcome;
use tokio::time::Instant;
use tokio_util::sync::CancellationToken;

use crate::start_key_unlock::KEY_PROMPT_MARGIN;

/// The asker a session start's vault prompt goes through: `inner` asks the operator; this makes the
/// wait a step of the start reported to `progress`, ends it when `cancel` fires, and bounds it so it
/// ends [`crate::start_key_unlock::KEY_PROMPT_MARGIN`] before `expires_at`, the start's deadline.
pub struct StartVaultAsker<'a> {
    inner: &'a dyn VaultPassphraseAsker,
    progress: &'a AttachmentProgressSink,
    cancel: &'a CancellationToken,
    expires_at: Instant,
}

impl<'a> StartVaultAsker<'a> {
    /// The asker of a start whose progress goes to `progress`, cancelled by `cancel`, whose
    /// deadline is `expires_at`; `inner` raises the prompts.
    #[must_use]
    pub fn new(
        inner: &'a dyn VaultPassphraseAsker,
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
impl VaultPassphraseAsker for StartVaultAsker<'_> {
    async fn ask(&self, request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
        let detail = format!(
            "waiting for the passphrase of {}'s credential vault on {}",
            request.operator, request.daemon_label
        );
        let Some(left) = self
            .expires_at
            .saturating_duration_since(Instant::now())
            .checked_sub(KEY_PROMPT_MARGIN)
            .filter(|left| !left.is_zero())
        else {
            // No time left to wait in: ask nobody, so no prompt is raised that nobody could
            // answer before the start gives up.
            log::info!(
                "start does not wait for the passphrase of {}'s credential vault on {}: its \
                 deadline is too close",
                request.operator,
                request.daemon_label
            );
            return AskpassOutcome::Expired;
        };
        log::info!(
            "start waits for the passphrase of {}'s credential vault on {}, asked of {}",
            request.operator,
            request.daemon_label,
            request.operator
        );
        self.progress
            .begin_phase_about(StartStep::VaultUnlock, &detail);
        let bounded = VaultPassphraseRequest {
            wait: tddy_ssh_key::PromptWait::Within(request.wait.ttl().min(left)),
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
            self.progress.end_phase(StartStep::VaultUnlock);
        }
        outcome
    }
}

/// The vault a start on this daemon reads: the daemon's open vaults, its one unlock throttle, and
/// the label the operator knows the daemon by.
#[derive(Clone, Copy)]
pub struct StartVault<'a> {
    pub vaults: &'a dyn CredentialVaults,
    pub throttle: &'a dyn UnlockGate,
    pub daemon_label: &'a str,
}

/// Whether a start `req` may ask for its owner's vault passphrase: [`VaultPrompting::FailFast`]
/// for a daemon with no askpass endpoint or a caller with no GitHub user;
/// [`VaultPrompting::AskOperator`] otherwise — waiting `AtStart` for a start made at the
/// New-session form, and `MidSession` in the inbox of the orchestrating session for a start an
/// agent tool made (it names that session in `orchestrator_session_id`), as for a key.
pub fn start_vault_prompting<'a>(
    req: &StartSessionRequest,
    operator: Option<&'a str>,
    asker: Option<&'a dyn VaultPassphraseAsker>,
) -> VaultPrompting<'a> {
    // Nobody is at a form to answer an agent tool's start, so the owner of the orchestrating
    // session is asked through the inbox, where the prompt can outlive the start.
    let wait = if req.orchestrator_session_id.trim().is_empty() {
        tddy_ssh_key::PromptWait::AtStart
    } else {
        tddy_ssh_key::PromptWait::MidSession
    };
    match (operator, asker) {
        (Some(operator), Some(asker)) => VaultPrompting::AskOperator {
            operator,
            asker,
            wait,
            about: VaultPromptAbout {
                // The start's own session does not exist yet: the prompt belongs to the session
                // that is orchestrating it, when an agent tool made the start.
                session_id: Some(req.orchestrator_session_id.trim())
                    .filter(|session_id| !session_id.is_empty())
                    .map(str::to_string),
                operation: VaultOperation::SessionStart,
            },
        },
        _ => VaultPrompting::FailFast,
    }
}

/// Settle the vault of the start `req`'s owner (`operator`) before the start dispatches: through
/// [`tddy_accounts::settle_vault`], asking through a [`StartVaultAsker`] over `asker` that reports to
/// `progress`, honours `cancel` and knows the start ends at `expires_at`. A refusal is the start's
/// operator-facing failure, naming the vault and the daemon.
#[allow(clippy::too_many_arguments)]
impl crate::launch_ports::LaunchSessions {
    /// Settle the vault a start on this daemon reads, before the CLI/tool dispatch: a locked one
    /// is asked for once, here, so every later vault read in the start finds it open.
    ///
    /// Nothing is settled on a host that keeps no vaults, or with no throttle wired: the start
    /// reads fail per-read, as before `#vault-prompt` 3/5.
    pub(crate) async fn settle_the_start_vault(
        &self,
        req: &StartSessionRequest,
        progress: &AttachmentProgressSink,
        bounds: crate::start_key_unlock::StartBounds<'_>,
    ) -> Result<(), Status> {
        let (Some(vaults), Some(throttle)) =
            (self.vaults.as_deref(), self.unlock_throttle.as_deref())
        else {
            return Ok(());
        };
        let asker = self
            .askpass
            .as_deref()
            .map(|inner| StartVaultAsker::new(inner, progress, bounds.cancel, bounds.expires_at));
        let operator = self.operator_of(req);
        settle_the_start_vault(
            StartVault {
                vaults,
                throttle,
                daemon_label: &self.daemon_label,
            },
            req,
            operator.as_deref(),
            asker
                .as_ref()
                .map(|asker| asker as &dyn VaultPassphraseAsker),
            progress,
            bounds.cancel,
            bounds.expires_at,
        )
        .await
    }
}

pub async fn settle_the_start_vault(
    vault: StartVault<'_>,
    req: &StartSessionRequest,
    operator: Option<&str>,
    asker: Option<&dyn VaultPassphraseAsker>,
    progress: &AttachmentProgressSink,
    cancel: &CancellationToken,
    expires_at: Instant,
) -> Result<(), Status> {
    let start_asker = asker.map(|inner| StartVaultAsker::new(inner, progress, cancel, expires_at));
    let prompting = start_vault_prompting(
        req,
        operator,
        start_asker
            .as_ref()
            .map(|asker| asker as &dyn VaultPassphraseAsker),
    );
    settle_vault(
        vault.vaults,
        vault.throttle,
        vault.daemon_label,
        operator.unwrap_or_default(),
        prompting,
    )
    .await
    .map_err(|refusal| refusal.status())
}
