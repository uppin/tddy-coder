use crate::connection_service::DaemonSessionHost;
use std::sync::Arc;

impl DaemonSessionHost {
    /// Act on the operator's own GitHub credential for PR-status reads (builder). The vaults are
    /// the ones the auth service opens at login and reopens at refresh; without them, PR status
    /// reports itself unavailable. The trunk watch's project source reads them from its shared
    /// late-bound cell, so a watch installed before this is filled too.
    pub fn with_credential_vaults(
        mut self,
        vaults: Arc<dyn tddy_credentials_api::api::CredentialVaults>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_credential_vaults");
        self.installs.credential_vaults = Some(Arc::clone(&vaults));
        if let Some(watching) = &self.installs.trunk_watching {
            watching.vaults.put(vaults);
        }
        self
    }

    /// Throttle the launch gate's vault prompt through `throttle` (builder): the daemon's one
    /// [`tddy_credentials_api::api::UnlockGate`], shared with `UnlockVault`, so a wrong passphrase
    /// typed into either counts against the same backoff (`#vault-prompt` 3/5). Without it a
    /// start settles nothing and reads fail per-read, as before.
    pub fn with_unlock_throttle(
        mut self,
        throttle: Arc<dyn tddy_credentials_api::api::UnlockGate>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_unlock_throttle");
        self.installs.unlock_throttle = Some(throttle);
        self
    }

    /// Ask `probe` who an account's token belongs to when a session needs a commit identity the
    /// vault record does not carry (builder). Without it such a derivation is refused.
    pub fn with_account_identity_probe(
        mut self,
        probe: tddy_agent_launch::session_acting_identity::AccountIdentityProbe,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_account_identity_probe");
        self.installs.account_identity_probe = Some(probe);
        self
    }

    /// Ask this `gh` for a Local gh project's identity and token (builder), instead of the one on
    /// the spawned child's `PATH`.
    pub fn with_github_cli(mut self, github_cli: tddy_host_service::GithubCli) -> Self {
        self.github_cli = github_cli;
        self
    }

    /// Read the Coder account of a session whose target is a Coder workspace from `credentials`
    /// (builder) — the daemon's vaults — at its start and at every resume.
    pub fn with_coder_credentials(
        mut self,
        credentials: Arc<dyn tddy_host_service::coder_workspaces::CoderCredentialSource>,
    ) -> Self {
        self.ports.coder_credentials = credentials;
        self
    }
}
