//! The prompt asker and the key gate the daemon-run git settles its SSH key through
//! (`#key-unlock` 1/7, 5/7), built once and shared: the session host asks through the asker, the
//! worktree service and the queue fetch settle through the gate.

use std::sync::Arc;

use tddy_host_service::askpass::AskpassEndpoint;
use tddy_host_service::ssh_agent::AgentSocketResolver as _;
use tddy_session_lifecycle::host_prompts::HostPromptRegistry;

use super::BuildContext;

impl BuildContext {
    /// The prompt asker a key's passphrase is answered through (`#key-unlock` 1/7): the host
    /// prompts, the wait and the decrypt. There is no loopback route to bind any more — the
    /// loader carries the passphrase to `ssh-add`'s stdin itself. Beside it, the gate that
    /// settles the daemon-run git's SSH key before it runs (`#key-unlock` 5/7): n1's loader over
    /// this host's spawn backend, asking through the asker, the key loaded into the OS user's
    /// agent for the configured lifetime.
    pub(super) fn askpass_endpoint_and_key_gate(
        &self,
        host_prompts: &Arc<dyn HostPromptRegistry>,
        host_service: &Arc<tddy_host_service::HostServiceImpl>,
    ) -> (
        Arc<AskpassEndpoint>,
        Arc<dyn tddy_worktree_service::git_key_gate::GitKeyGate>,
    ) {
        let askpass_endpoint = Arc::new(AskpassEndpoint::new(
            Arc::clone(host_prompts),
            host_service.host_keypair(),
        ));
        let gate = Arc::new(tddy_daemon_rpc::git_key_gate::SettlingGitKeyGate {
            fs: std::sync::Arc::new(tddy_fs::DiskFs),
            backend: self.options.spawn_backend.clone(),
            agent_socket_for: Arc::new(|os_user| {
                tddy_host_service::ssh_agent::WellKnownAgentSockets::new(std::sync::Arc::new(
                    tddy_fs::DiskFs,
                ))
                .socket_for(os_user)
            }),
            asker: Arc::clone(&askpass_endpoint) as Arc<dyn tddy_ssh_key::OperatorPassphrase>,
            loading: tddy_ssh_key::KeyLoading {
                lifetime: tddy_ssh_key::KeyLifetime::from_config_seconds(
                    self.config
                        .ssh_keys
                        .as_ref()
                        .and_then(|keys| keys.agent_lifetime_seconds),
                ),
                site: tddy_ssh_key::KeySite::DaemonHost {
                    askpass: tddy_agent_launch::clone_ssh_env::resolve_askpass_path(),
                },
            },
        });
        (askpass_endpoint, gate)
    }
}
