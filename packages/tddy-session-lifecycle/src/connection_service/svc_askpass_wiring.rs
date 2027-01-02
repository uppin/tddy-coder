use std::sync::Arc;

use async_trait::async_trait;
use tddy_accounts_api::api::VaultPassphraseAsker;
use tddy_remote_shell_api::api::RemoteShell;
use tddy_ssh_key_api::api::{
    GitKey, KeyLoading, KeyPrompting, KeyRefusal, KeySettler, OperatorPassphrase, SshDestination,
};

use crate::connection_service::launch_ports::OperatorAskers;
use crate::connection_service::DaemonSessionHost;

/// The settler of a host that was given none: it settles nothing and says so.
struct NoKeySettler;

#[async_trait]
impl KeySettler for NoKeySettler {
    async fn settle_key(
        &self,
        shell: &dyn RemoteShell,
        _destination: &SshDestination,
        _prompting: KeyPrompting<'_>,
        _loading: &KeyLoading,
    ) -> Result<GitKey, KeyRefusal> {
        Err(KeyRefusal::Unreachable {
            shell: shell.address(),
            reason: "this host was given nothing that settles SSH keys".to_string(),
        })
    }
}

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

    /// Install what makes a locked SSH key usable (builder).
    #[must_use]
    pub fn with_key_settler(mut self, settler: Arc<dyn KeySettler>) -> Self {
        self.debug_assert_rpc_families_not_installed("with_key_settler");
        self.installs.key_settler = Some(settler);
        self
    }

    /// The installed settler, or one that refuses every settle by name.
    pub(crate) fn key_settler(&self) -> Arc<dyn KeySettler> {
        match &self.installs.key_settler {
            Some(settler) => Arc::clone(settler),
            None => Arc::new(NoKeySettler),
        }
    }
}
