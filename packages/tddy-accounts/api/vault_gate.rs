//! The vocabulary of the gate an operation passes before it reads a credential vault: what is asked
//! of the vault's owner, the port that asks them, and why a gate lets nothing through. No vault is
//! opened here.

use std::time::Duration;

use async_trait::async_trait;
use tddy_rpc::{Code, Status};
use tddy_ssh_key_api::api::{AskpassOutcome, PromptWait};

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

/// What lets an operation that reads `subject`'s vault on this daemon through.
#[async_trait]
pub trait VaultGate: Send + Sync {
    /// At once when the vault is open; when it is locked and `prompting` may ask, once its owner's
    /// passphrase opened it; otherwise refused.
    async fn settle(
        &self,
        subject: &str,
        prompting: VaultPrompting<'_>,
    ) -> Result<(), VaultRefusal>;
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
