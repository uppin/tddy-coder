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
use tddy_accounts::{VaultPassphraseAsker, VaultPassphraseRequest, VaultPrompting};
use tddy_credentials::{SessionVaults, UnlockThrottle};
use tddy_rpc::Status;
use tddy_service::proto::session::StartSessionRequest;
use tddy_session_files::attachment_progress::AttachmentProgressSink;
use tddy_ssh_key::AskpassOutcome;
use tddy_task::CancellationToken;
use tokio::time::Instant;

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
        let _ = (
            request,
            self.inner,
            self.progress,
            self.cancel,
            self.expires_at,
        );
        todo!("TODO(vault-unlock-gate): the StartKeyAsker shape for the vault")
    }
}

/// The vault a start on this daemon reads: the daemon's open vaults, its one unlock throttle, and
/// the label the operator knows the daemon by.
#[derive(Clone, Copy)]
pub struct StartVault<'a> {
    pub vaults: &'a SessionVaults,
    pub throttle: &'a UnlockThrottle,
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
    let _ = (req, operator, asker);
    todo!("TODO(vault-unlock-gate): start_vault_prompting, the start_prompting rule for the vault")
}

/// Settle the vault of the start `req`'s owner (`operator`) before the start dispatches: through
/// [`tddy_accounts::settle_vault`], asking through a [`StartVaultAsker`] over `asker` that reports to
/// `progress`, honours `cancel` and knows the start ends at `expires_at`. A refusal is the start's
/// operator-facing failure, naming the vault and the daemon.
#[allow(clippy::too_many_arguments)]
pub async fn settle_the_start_vault(
    vault: StartVault<'_>,
    req: &StartSessionRequest,
    operator: Option<&str>,
    asker: Option<&dyn VaultPassphraseAsker>,
    progress: &AttachmentProgressSink,
    cancel: &CancellationToken,
    expires_at: Instant,
) -> Result<(), Status> {
    let _ = (vault, req, operator, asker, progress, cancel, expires_at);
    todo!("TODO(vault-unlock-gate): settle the start's vault; called once in start_here_body")
}
