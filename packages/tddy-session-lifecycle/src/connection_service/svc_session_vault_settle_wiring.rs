//! The vault settle a [`DaemonSessionHost`] carries for its running sessions (`#vault-prompt` 5/5):
//! installed by the composition root, read by the agent's GitHub credential, the resume paths and
//! the work-item and work-queue tools before they read the owner's vault.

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
}
