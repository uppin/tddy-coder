//! A running session's interactive vault reads wait for a locked vault's passphrase
//! (`#vault-prompt` 5/5).
//!
//! A start already asks for it (`start_vault_unlock`, `#vault-prompt` 3/5). Once a session runs,
//! the vault it reads can lock again — its idle lifetime ran out — and four of its reads are made
//! because somebody is waiting on them: the agent's `github-token`, the work-item git tools, the
//! work-queue tools, and a resume. Each settles the owner's vault through the gate the start uses
//! ([`settle_vault`]), asking the owner in the session's inbox and waiting [`PromptWait::MidSession`]
//! (a resume: [`PromptWait::AtStart`], since the operator just pressed the button). A background
//! read — the trunk watch, PR status, a schedule — never asks: it reads with no settle at all and is
//! refused while the vault is locked, as before.
//!
//! One [`SessionVaultSettle`] per daemon, installed on its host: the vaults, the shared unlock
//! throttle, the name the operator knows the daemon by, and who asks the owner.
//!
//! [`settle_vault`]: tddy_accounts::vault_gate::settle_vault
//! [`PromptWait::MidSession`]: tddy_ssh_key::PromptWait::MidSession
//! [`PromptWait::AtStart`]: tddy_ssh_key::PromptWait::AtStart

use std::sync::Arc;

use tddy_accounts::vault_gate::{VaultOperation, VaultPassphraseAsker};
use tddy_credentials::{SessionVaults, UnlockThrottle};
use tddy_rpc::Status;

/// What a running session settles its owner's vault with.
#[derive(Clone)]
pub struct SessionVaultSettle {
    vaults: Arc<SessionVaults>,
    throttle: Arc<UnlockThrottle>,
    daemon_label: String,
    asker: Option<Arc<dyn VaultPassphraseAsker>>,
}

impl SessionVaultSettle {
    /// Settle over `vaults` and `throttle` (the daemon's one throttle, shared with `UnlockVault`),
    /// naming this daemon `daemon_label`, asking through `asker` — `None` on a daemon with nobody to
    /// ask, where a locked vault is refused at once.
    pub fn new(
        vaults: Arc<SessionVaults>,
        throttle: Arc<UnlockThrottle>,
        daemon_label: impl Into<String>,
        asker: Option<Arc<dyn VaultPassphraseAsker>>,
    ) -> Self {
        Self {
            vaults,
            throttle,
            daemon_label: daemon_label.into(),
            asker,
        }
    }

    /// Settle `owner`'s vault for `operation` of the running session `session_id`, asking `owner`
    /// in that session's inbox and waiting [`tddy_ssh_key::PromptWait::MidSession`]. `Ok` at once on
    /// an open vault; the refusal names the vault and the daemon, never a secret.
    pub async fn mid_session(
        &self,
        owner: &str,
        session_id: &str,
        operation: VaultOperation,
    ) -> Result<(), Status> {
        let _ = (owner, session_id, operation);
        let _ = (
            &self.vaults,
            &self.throttle,
            &self.daemon_label,
            &self.asker,
        );
        todo!("TODO(mid-session-vault-unlock): settle_vault, MidSession, about the session")
    }

    /// Settle `owner`'s vault before resuming `session_id`, waiting
    /// [`tddy_ssh_key::PromptWait::AtStart`] — before the resume resolves the session's account.
    pub async fn before_resume(&self, owner: &str, session_id: &str) -> Result<(), Status> {
        let _ = (owner, session_id);
        todo!("TODO(mid-session-vault-unlock): settle_vault, AtStart, VaultOperation::Resume")
    }
}
