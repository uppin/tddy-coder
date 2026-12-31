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

use std::collections::HashMap;
use std::sync::Arc;

use tddy_accounts::vault_gate::{
    settle_vault, VaultOperation, VaultPassphraseAsker, VaultPromptAbout, VaultPrompting,
};
use tddy_credentials_api::api::{CredentialVaults, UnlockGate};
use tddy_rpc::Status;
use tddy_ssh_key::PromptWait;
use tokio::sync::{Mutex, OwnedMutexGuard};

/// What a running session settles its owner's vault with.
#[derive(Clone)]
pub struct SessionVaultSettle {
    vaults: Arc<dyn CredentialVaults>,
    throttle: Arc<dyn UnlockGate>,
    daemon_label: String,
    asker: Option<Arc<dyn VaultPassphraseAsker>>,
    /// One lock per vault owner: concurrent settles of one owner's vault share the one prompt
    /// the first raises, instead of each raising its own (`#vault-prompt` 5/5, coalescing). The
    /// map is on the shared `Arc`, so every clone of this settle coalesces with the others.
    coalesce: Arc<Mutex<HashMap<String, Arc<Mutex<()>>>>>,
}

impl SessionVaultSettle {
    /// Settle over `vaults` and `throttle` (the daemon's one throttle, shared with `UnlockVault`),
    /// naming this daemon `daemon_label`, asking through `asker` — `None` on a daemon with nobody to
    /// ask, where a locked vault is refused at once.
    pub fn new(
        vaults: Arc<dyn CredentialVaults>,
        throttle: Arc<dyn UnlockGate>,
        daemon_label: impl Into<String>,
        asker: Option<Arc<dyn VaultPassphraseAsker>>,
    ) -> Self {
        Self {
            vaults,
            throttle,
            daemon_label: daemon_label.into(),
            asker,
            coalesce: Arc::new(Mutex::new(HashMap::new())),
        }
    }

    /// Hold the calling owner's coalescing lock: concurrent settles of one owner's vault run one
    /// after another, so the first one's prompt (and its single wrong-answer count against the
    /// throttle) serves them all; a vault it opened lets the rest through asking nobody.
    async fn owner_lock(&self, owner: &str) -> OwnedMutexGuard<()> {
        let slot = {
            let mut coalesce = self.coalesce.lock().await;
            coalesce
                .entry(owner.to_string())
                .or_insert_with(|| Arc::new(Mutex::new(())))
                .clone()
        };
        slot.lock_owned().await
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
        let _held = self.owner_lock(owner).await;
        let prompting = match self.asker.as_ref() {
            Some(asker) => VaultPrompting::AskOperator {
                operator: owner,
                asker: asker.as_ref(),
                wait: PromptWait::MidSession,
                about: VaultPromptAbout {
                    session_id: Some(session_id.to_string()),
                    operation,
                },
            },
            None => VaultPrompting::FailFast,
        };
        settle_vault(
            &*self.vaults,
            &*self.throttle,
            &self.daemon_label,
            owner,
            prompting,
        )
        .await
        .map_err(|refusal| refusal.status())
    }

    /// Settle `owner`'s vault before resuming `session_id`, waiting
    /// [`tddy_ssh_key::PromptWait::AtStart`] — before the resume resolves the session's account.
    pub async fn before_resume(&self, owner: &str, session_id: &str) -> Result<(), Status> {
        let _held = self.owner_lock(owner).await;
        let prompting = match self.asker.as_ref() {
            Some(asker) => VaultPrompting::AskOperator {
                operator: owner,
                asker: asker.as_ref(),
                wait: PromptWait::AtStart,
                about: VaultPromptAbout {
                    session_id: Some(session_id.to_string()),
                    operation: VaultOperation::Resume,
                },
            },
            None => VaultPrompting::FailFast,
        };
        settle_vault(
            &*self.vaults,
            &*self.throttle,
            &self.daemon_label,
            owner,
            prompting,
        )
        .await
        .map_err(|refusal| refusal.status())
    }
}
