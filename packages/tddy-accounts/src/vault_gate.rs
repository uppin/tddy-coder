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
use tddy_credentials::{SecretString, SessionVaults, UnlockThrottle, VaultError, VaultState};
use tddy_rpc::{Code, Status};
use tddy_ssh_key_api::api::{AskpassOutcome, Passphrase, PromptWait};

/// How many passphrases one gate asks for before it gives up: the first and two retries.
pub const MAX_VAULT_PASSPHRASE_TRIES: u8 = 3;

/// The operation waiting on the vault, shown to its owner beside the prompt.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum VaultOperation {
    /// A session start on this daemon.
    SessionStart,
    /// A running session's agent asking for its GitHub token (`#vault-prompt` 5/5).
    AgentGithub,
    /// A work-item git tool (merge, close, repoint, set parents, …) reaching GitHub.
    WorkItemGit,
    /// A work-queue tool (propagation, landing, …) reaching GitHub.
    WorkQueue,
    /// Resuming a stopped session, before its account is resolved.
    Resume,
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
        let Self {
            owner,
            daemon_label,
            reason,
        } = self;
        match reason {
            VaultRefusalReason::Locked => Status::failed_precondition(format!(
                "{owner}'s credential vault on {daemon_label} is locked"
            )),
            VaultRefusalReason::Uninitialized => Status::failed_precondition(format!(
                "{owner} has no credential vault on {daemon_label}; sign in to create one"
            )),
            VaultRefusalReason::WrongPassphrase => Status::failed_precondition(format!(
                "{MAX_VAULT_PASSPHRASE_TRIES} passphrases did not open {owner}'s credential vault \
                 on {daemon_label}"
            )),
            VaultRefusalReason::Refused(reason) => Status::failed_precondition(format!(
                "{reason}, so {owner}'s credential vault on {daemon_label} stays locked"
            )),
            VaultRefusalReason::Expired => Status::failed_precondition(format!(
                "{owner} did not answer the passphrase prompt for their credential vault on \
                 {daemon_label} in time"
            )),
            VaultRefusalReason::Throttled(wait) => Status {
                code: Code::ResourceExhausted,
                message: format!(
                    "too many wrong passphrases for {owner}'s credential vault on {daemon_label}; \
                     retry after {} s",
                    whole_seconds(*wait)
                ),
            },
            VaultRefusalReason::Unavailable(reason) => Status::internal(reason.clone()),
        }
    }
}

/// `wait` rounded up to whole seconds, so a retry after the stated time is never still refused.
fn whole_seconds(wait: Duration) -> u64 {
    wait.as_secs() + u64::from(wait.subsec_nanos() > 0)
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
                throttle.record(subject, &outcome);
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
    vaults: &SessionVaults,
    subject: &str,
    passphrase: &Passphrase,
) -> Result<(), VaultError> {
    let Ok(answer) = std::str::from_utf8(passphrase.as_bytes()) else {
        return Err(VaultError::Locked);
    };
    vaults.open_from_prompt(subject, &SecretString::new(answer))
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
        let vaults = SessionVaults::new(std::sync::Arc::new(tddy_fs_testing::DiskFs), dir.path());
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
