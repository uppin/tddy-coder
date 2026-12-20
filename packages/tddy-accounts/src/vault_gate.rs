//! The gate an operation passes before it reads a credential vault (`#vault-prompt` 3/5): an open
//! vault passes at once; a **locked** one is asked for — its owner is prompted for the passphrase,
//! up to [`MAX_VAULT_PASSPHRASE_TRIES`] times, through the daemon's one [`UnlockThrottle`] — and
//! opened without an unlock slot; an uninitialized one is refused without a prompt (operator
//! decision 2026-12-20: creating a vault stays the sign-in's job).
//!
//! The passphrase is held only as a [`SecretString`] for the one open it is used for, and never
//! reaches a log line, an error or a response.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-20-vault-prompt-unlock-gate.md

use std::time::Duration;

use async_trait::async_trait;
use tddy_credentials::{SessionVaults, UnlockThrottle};
use tddy_rpc::Status;
use tddy_ssh_key::{AskpassOutcome, PromptWait};

/// How many passphrases one gate asks for before it gives up: the first and two retries.
pub const MAX_VAULT_PASSPHRASE_TRIES: u8 = 3;

/// The operation waiting on the vault, shown to its owner beside the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultOperation {
    /// A session start on this daemon.
    SessionStart,
}

/// Which session a vault prompt belongs to, and what it holds up.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultPromptAbout {
    /// The session whose inbox shows the prompt; `None` for a start at the New-session form.
    pub session_id: Option<String>,
    pub operation: VaultOperation,
}

/// One ask for a vault's passphrase.
#[derive(Debug, Clone)]
pub struct VaultPassphraseRequest<'a> {
    /// The vault's owner — the GitHub user who is asked, and whose vault it is.
    pub operator: &'a str,
    /// The daemon whose vault it is, as the operator knows it.
    pub daemon_label: &'a str,
    pub wait: PromptWait,
    pub about: VaultPromptAbout,
    /// 1 for the first ask; more when the previous answer did not open the vault.
    pub attempt: u8,
}

/// What asks a vault's owner for its passphrase: the daemon's askpass endpoint, wrapped by an
/// operation that bounds the wait (a start's deadline and cancel).
#[async_trait]
pub trait VaultPassphraseAsker: Send + Sync {
    async fn ask(&self, request: VaultPassphraseRequest<'_>) -> AskpassOutcome;
}

/// Whether a gate may ask for a locked vault's passphrase.
pub enum VaultPrompting<'a> {
    /// Nobody can be asked (no askpass endpoint, or a caller with no GitHub user): a locked vault
    /// is refused at once, as before `#vault-prompt`.
    FailFast,
    /// Ask `operator` through `asker`, waiting `wait`, about `about`.
    AskOperator {
        operator: &'a str,
        asker: &'a dyn VaultPassphraseAsker,
        wait: PromptWait,
        about: VaultPromptAbout,
    },
}

/// Why a gate let nothing through.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum VaultRefusalReason {
    /// Locked, and nobody could be asked.
    Locked,
    /// No vault was ever created here: the owner signs in to create one.
    Uninitialized,
    /// [`MAX_VAULT_PASSPHRASE_TRIES`] answers, none of which opened it.
    WrongPassphrase,
    /// The operation stopped waiting, or the owner declined; the reason carries no secret.
    Refused(String),
    /// Nobody answered in time.
    Expired,
    /// The owner still owes a wait for wrong passphrases.
    Throttled(Duration),
    /// The vault could not be read or written; the reason carries no secret.
    Unavailable(String),
}

/// A gate that let nothing through, naming the vault and the daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct VaultRefusal {
    /// The vault's owner.
    pub owner: String,
    /// The daemon whose vault it is.
    pub daemon_label: String,
    pub reason: VaultRefusalReason,
}

impl VaultRefusal {
    /// The operator-facing status: names the vault's owner and the daemon, never a secret.
    #[must_use]
    pub fn status(&self) -> Status {
        todo!("TODO(vault-unlock-gate): operator-facing refusal status")
    }
}

/// Let an operation that reads `subject`'s vault on this daemon (`daemon_label`) through: at once
/// when it is open; when it is locked and `prompting` may ask, once its owner's passphrase opened
/// it (slot-less, through `throttle`); otherwise refused.
pub async fn settle_vault(
    vaults: &SessionVaults,
    throttle: &UnlockThrottle,
    daemon_label: &str,
    subject: &str,
    prompting: VaultPrompting<'_>,
) -> Result<(), VaultRefusal> {
    let _ = (vaults, throttle, daemon_label, subject, prompting);
    todo!("TODO(vault-unlock-gate): settle_vault")
}

#[cfg(test)]
mod tests {
    use std::sync::atomic::{AtomicUsize, Ordering};

    use pretty_assertions::assert_eq;
    use tddy_credentials::{
        AccountId, CredentialRecord, ProviderId, SecretString, VaultState, FIRST_VERSION,
    };

    use super::*;

    const THE_OPERATOR: &str = "ada";

    /// An owner who would answer anything, counting how often they were asked.
    #[derive(Default)]
    struct ACountingOwner {
        asked: AtomicUsize,
    }

    #[async_trait]
    impl VaultPassphraseAsker for ACountingOwner {
        async fn ask(&self, _request: VaultPassphraseRequest<'_>) -> AskpassOutcome {
            self.asked.fetch_add(1, Ordering::SeqCst);
            AskpassOutcome::Expired
        }
    }

    #[tokio::test]
    async fn settle_vault_on_an_open_vault_asks_nobody() {
        // Given ada's vault, created at her sign-in and open on this daemon
        let dir = tempfile::tempdir().unwrap();
        let vaults = SessionVaults::new(dir.path());
        vaults
            .retain(
                THE_OPERATOR,
                CredentialRecord {
                    provider: ProviderId::new("github"),
                    account: AccountId::new(THE_OPERATOR),
                    label: "Work".to_string(),
                    secret: SecretString::new("gho_from_the_sign_in"),
                    metadata: Default::default(),
                    updated_at: 1,
                    version: FIRST_VERSION,
                },
            )
            .unwrap();
        vaults
            .create(
                THE_OPERATOR,
                &SecretString::new("correct horse battery staple"),
            )
            .unwrap();
        let owner = ACountingOwner::default();

        // When a start settles her vault, allowed to ask her
        let settled = settle_vault(
            &vaults,
            &UnlockThrottle::default(),
            "workstation",
            THE_OPERATOR,
            VaultPrompting::AskOperator {
                operator: THE_OPERATOR,
                asker: &owner,
                wait: PromptWait::AtStart,
                about: VaultPromptAbout {
                    session_id: None,
                    operation: VaultOperation::SessionStart,
                },
            },
        )
        .await;

        // Then it passed, nobody was asked, and the vault is still open
        assert_eq!(
            (
                settled,
                owner.asked.load(Ordering::SeqCst),
                vaults.state(THE_OPERATOR)
            ),
            (Ok(()), 0, VaultState::Open)
        );
    }
}
