use std::sync::Arc;

use crate::connection_service::launch_ports::OperatorAskers;
use crate::connection_service::DaemonSessionHost;
use tddy_accounts_api::api::VaultPassphraseAsker;
use tddy_ssh_key_api::api::OperatorPassphrase;

impl DaemonSessionHost {
    /// Install the endpoint a clone's `SSH_ASKPASS` helper asks for a key passphrase (builder).
    ///
    /// It must raise its prompts on the registry, and decrypt with the keypair, the host service
    /// streams them from — otherwise the prompt never reaches the browser.
    #[must_use]
    pub fn with_askpass_endpoint(
        mut self,
        endpoint: Arc<impl OperatorPassphrase + VaultPassphraseAsker + 'static>,
    ) -> Self {
        self.debug_assert_rpc_families_not_installed("with_askpass_endpoint");
        self.installs.askpass = Some(OperatorAskers::of(endpoint));
        self
    }
}
