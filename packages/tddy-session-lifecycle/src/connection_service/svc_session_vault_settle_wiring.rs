//! The vault settle a [`DaemonSessionHost`] carries for its running sessions (`#vault-prompt` 5/5):
//! installed by the composition root, read by the agent's GitHub credential, the resume paths and
//! the work-item and work-queue tools before they read the owner's vault.

use std::sync::Arc;

use tddy_agent_launch::session_vault_settle::SessionVaultSettle;

use super::DaemonSessionHost;

impl DaemonSessionHost {
    /// Install what a running session settles its owner's locked vault with (builder pattern).
    #[must_use]
    pub fn with_session_vault_settle(mut self, settle: SessionVaultSettle) -> Self {
        self.installs.session_vault_settle = Some(settle);
        self
    }

    /// This host's vault settle, or `None` when the composition root installed none — a locked
    /// vault is then refused at once, as before.
    pub fn session_vault_settle(&self) -> Option<SessionVaultSettle> {
        self.installs.session_vault_settle.clone()
    }

    /// Install the settle the composition root wires from what it already installed: the
    /// credential vaults, the daemon's one unlock throttle (the same `Arc` `UnlockVault` gates
    /// through, so a wrong passphrase typed into either counts against the same backoff), the
    /// askpass endpoint, and the durable base instance id the operator knows this daemon by.
    /// No vaults or no throttle installs nothing: a locked vault is then refused at once, as
    /// before. No askpass installs a settle nobody can be asked through, which refuses a locked
    /// vault at once too.
    #[must_use]
    pub fn install_session_vault_settle(mut self) -> Self {
        let (Some(vaults), Some(throttle)) = (
            self.installs.credential_vaults.clone(),
            self.installs.unlock_throttle.clone(),
        ) else {
            return self;
        };
        let asker = self
            .installs
            .askpass
            .clone()
            .map(|endpoint| endpoint as Arc<dyn tddy_accounts_api::api::VaultPassphraseAsker>);
        self.installs.session_vault_settle = Some(SessionVaultSettle::new(
            vaults,
            throttle,
            tddy_daemon_kernel::daemon_identity::local_base_instance_id_for_config(self.config()),
            asker,
        ));
        self
    }
}
