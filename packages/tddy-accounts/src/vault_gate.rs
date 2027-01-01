//! The gate an operation passes before it reads a credential vault (`#vault-prompt` 3/5): an open
//! vault passes at once; a **locked** one is asked for — its owner is prompted for the passphrase,
//! up to [`MAX_VAULT_PASSPHRASE_TRIES`] times, through the daemon's one [`UnlockGate`] — and
//! opened without an unlock slot; an uninitialized one is refused without a prompt (operator
//! decision 2026-12-20: creating a vault stays the sign-in's job).
//!
//! The passphrase is held only as a [`SecretString`] for the one open it is used for, and never
//! reaches a log line, an error or a response.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md

use std::sync::Arc;

use async_trait::async_trait;
use tddy_accounts_api::api::VaultGate;
use tddy_credentials_api::api::{
    CredentialVaults, SecretString, UnlockGate, VaultError, VaultState,
};
use tddy_ssh_key_api::api::{AskpassOutcome, Passphrase};

pub use tddy_accounts_api::api::{
    VaultOperation, VaultPassphraseAsker, VaultPassphraseRequest, VaultPromptAbout, VaultPrompting,
    VaultRefusal, VaultRefusalReason, MAX_VAULT_PASSPHRASE_TRIES,
};

/// The daemon's [`VaultGate`]: [`settle_vault`] over the vaults it keeps, its one unlock throttle
/// and the label the operator knows it by.
pub struct DaemonVaultGate {
    vaults: Arc<dyn CredentialVaults>,
    throttle: Arc<dyn UnlockGate>,
    daemon_label: String,
}

impl DaemonVaultGate {
    /// A gate over `vaults`, throttled by `throttle` (the one `UnlockVault` is gated through),
    /// naming this daemon `daemon_label`.
    #[must_use]
    pub fn new(
        vaults: Arc<dyn CredentialVaults>,
        throttle: Arc<dyn UnlockGate>,
        daemon_label: impl Into<String>,
    ) -> Self {
        Self {
            vaults,
            throttle,
            daemon_label: daemon_label.into(),
        }
    }
}

#[async_trait]
impl VaultGate for DaemonVaultGate {
    async fn settle(
        &self,
        subject: &str,
        prompting: VaultPrompting<'_>,
    ) -> Result<(), VaultRefusal> {
        settle_vault(
            &*self.vaults,
            &*self.throttle,
            &self.daemon_label,
            subject,
            prompting,
        )
        .await
    }
}

/// Let an operation that reads `subject`'s vault on this daemon (`daemon_label`) through: at once
/// when it is open; when it is locked and `prompting` may ask, once its owner's passphrase opened
/// it (slot-less, through `throttle`); otherwise refused.
pub async fn settle_vault(
    vaults: &dyn CredentialVaults,
    throttle: &dyn UnlockGate,
    daemon_label: &str,
    subject: &str,
    prompting: VaultPrompting<'_>,
) -> Result<(), VaultRefusal> {
    let refused = |reason| VaultRefusal {
        owner: subject.to_string(),
        daemon_label: daemon_label.to_string(),
        reason,
    };
    match vaults.state(subject) {
        VaultState::Open => return Ok(()),
        VaultState::Uninitialized => return Err(refused(VaultRefusalReason::Uninitialized)),
        VaultState::Locked => {}
    }
    let VaultPrompting::AskOperator {
        operator,
        asker,
        wait,
        about,
    } = prompting
    else {
        return Err(refused(VaultRefusalReason::Locked));
    };
    // One Argon2 derivation per try, on the calling task — as `open_without_passphrase` does — so
    // the derivation's cost is the attempt's, and a slow passphrase holds up no lock.
    for attempt in 1..=MAX_VAULT_PASSPHRASE_TRIES {
        let _turn = throttle.turn().await.map_err(|_| {
            refused(VaultRefusalReason::Unavailable(
                "the credential vault's key derivations have stopped".to_string(),
            ))
        })?;
        if let Err(throttled) = throttle.allow(subject) {
            return Err(refused(VaultRefusalReason::Throttled(
                throttled.retry_after,
            )));
        }
        let request = VaultPassphraseRequest {
            operator,
            daemon_label,
            wait,
            about: about.clone(),
            attempt,
        };
        match asker.ask(request).await {
            AskpassOutcome::Answer(passphrase) => {
                let outcome = try_open_from(vaults, subject, &passphrase);
                throttle.record_outcome(subject, outcome.as_ref().map(|_| ()));
                match outcome {
                    Ok(()) => return Ok(()),
                    Err(VaultError::Locked) => {}
                    Err(failed) => {
                        return Err(refused(VaultRefusalReason::Unavailable(failed.to_string())));
                    }
                }
            }
            AskpassOutcome::Refused(reason) => {
                return Err(refused(VaultRefusalReason::Refused(reason)));
            }
            AskpassOutcome::Expired => return Err(refused(VaultRefusalReason::Expired)),
        }
    }
    Err(refused(VaultRefusalReason::WrongPassphrase))
}

/// Open `subject`'s vault with an asked `passphrase`. Bytes that are no UTF-8 answer at all open
/// nothing: they count as a wrong passphrase, never as an error naming them.
fn try_open_from(
    vaults: &dyn CredentialVaults,
    subject: &str,
    passphrase: &Passphrase,
) -> Result<(), VaultError> {
    let Ok(answer) = std::str::from_utf8(passphrase.as_bytes()) else {
        return Err(VaultError::Locked);
    };
    vaults.open_from_prompt(subject, &SecretString::new(answer))
}
