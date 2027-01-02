//! Deciding how one clone reaches its remote, and settling its key before it runs.
//!
//! The key is settled where the start can wait on it — inside the cloner closure, on the blocking
//! pool, before the blocking clone ([`Self::settle_the_key`], driven through the runtime handle the
//! closure already carries). A settled clone runs in batch mode: its ssh asks nobody, finds the key
//! in the OS user's agent, and is handed no askpass helper, URL or token. A failure to settle is
//! remembered and returned to the caller as a precise [`Status`], because the cloner's own error
//! channel is a string that becomes `internal`.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_daemon_kernel::SessionUserResolver;
use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;
use tddy_rpc::Status;
use tddy_session_split::service_util::InstalledAgentSockets;
use tddy_spawn::clone_env::CloneSshEnv;
use tddy_spawn::os_user_shell::OsUserShell;
use tddy_spawn::supervisor_client::SpawnBackendChoice;
use tddy_ssh_key_api::api::{
    KeyLifetime, KeyLoading, KeyOperation, KeyPrompting, KeySettler, KeySite, OperatorPassphrase,
    PromptContext, PromptWait, SshDestination,
};

use crate::clone_ssh_env::{is_ssh_url, resolve_askpass_path, ClonePlan};
use crate::launch_ports::LaunchSessions;

/// What a clone runs with, after its key was settled.
pub(crate) struct PlannedClone {
    env: BTreeMap<String, String>,
}

impl PlannedClone {
    fn plain(env: BTreeMap<String, String>) -> Self {
        Self { env }
    }

    /// The variables to set on the `git clone` child.
    pub(crate) fn env(&self) -> &BTreeMap<String, String> {
        &self.env
    }
}

/// Decides each clone's [`PlannedClone`], and settles its key. Clones share the slot
/// [`Self::take_failure`] reads.
#[derive(Clone)]
pub(crate) struct ClonePlanner {
    facilitator_ssh_command: Option<String>,
    /// The prompt asker a locked key's passphrase is answered through. `None` on a host without a
    /// daemon runtime: its clones settle failing fast, so a key without a passphrase still works.
    askpass: Option<Arc<dyn OperatorPassphrase>>,
    /// What makes the clone's key usable.
    key_settler: Arc<dyn KeySettler>,
    os_user: String,
    user_resolver: SessionUserResolver,
    session_token: String,
    failure: Arc<Mutex<Option<Status>>>,
    /// Where the OS user's agent is. The host's own lookup unless [`Self::with_host_probes`] says
    /// otherwise.
    agents: Arc<dyn AgentSocketResolver>,
    /// Which privileged backend runs the OS user's commands (`ssh -G`, `ssh-keygen`, `ssh-add`).
    spawn_backend: SpawnBackendChoice,
    /// How long a key the loader loads stays in the agent (`ssh_keys.agent_lifetime_seconds`).
    lifetime: KeyLifetime,
}

/// Who a start's clones run for: the OS user, and the session token that names them.
pub(crate) struct CloneRequester<'a> {
    pub os_user: &'a str,
    pub user_resolver: SessionUserResolver,
    pub session_token: &'a str,
}

impl ClonePlanner {
    pub(crate) fn new(
        facilitator_ssh_command: Option<String>,
        askpass: Option<Arc<dyn OperatorPassphrase>>,
        key_settler: Arc<dyn KeySettler>,
        requester: CloneRequester<'_>,
        spawn_backend: SpawnBackendChoice,
        lifetime: KeyLifetime,
    ) -> Self {
        let CloneRequester {
            os_user,
            user_resolver,
            session_token,
        } = requester;
        Self {
            facilitator_ssh_command,
            askpass,
            key_settler,
            os_user: os_user.to_string(),
            user_resolver,
            session_token: session_token.to_string(),
            failure: Arc::default(),
            agents: Arc::new(InstalledAgentSockets),
            spawn_backend,
            lifetime,
        }
    }

    /// Plan against other answers to "where is the agent".
    #[cfg(test)]
    fn with_host_probes(mut self, agents: Arc<dyn AgentSocketResolver>) -> Self {
        self.agents = agents;
        self
    }

    /// A planner for the clones `launch` runs on behalf of the session `session_token` names.
    pub(crate) fn for_launch(
        launch: &LaunchSessions,
        facilitator_ssh_command: Option<String>,
        os_user: &str,
        session_token: &str,
    ) -> Self {
        let lifetime = launch
            .config
            .ssh_keys
            .as_ref()
            .map_or_else(KeyLifetime::default, |keys| {
                KeyLifetime::from_config_seconds(keys.agent_lifetime_seconds)
            });
        Self::new(
            facilitator_ssh_command,
            launch
                .askpass
                .as_ref()
                .map(|askers| Arc::clone(&askers.key)),
            Arc::clone(&launch.key_settler),
            CloneRequester {
                os_user,
                user_resolver: launch.user_resolver.clone(),
                session_token,
            },
            launch.spawn_backend.clone(),
            lifetime,
        )
    }

    /// The reason a clone was not started, when planning or settling refused one.
    pub(crate) fn take_failure(&self) -> Option<Status> {
        self.failure
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .take()
    }

    fn record_failure(&self, status: Status) {
        *self.failure.lock().unwrap_or_else(|e| e.into_inner()) = Some(status);
    }

    /// Make the key `git_url`'s ssh would use usable as this clone's OS user, before the clone
    /// runs: check it (`ssh -G`, `ssh-keygen`, the agent), ask the session's GitHub user for a
    /// locked key's passphrase and load it with `ssh-add -t` — the passphrase on the askpass
    /// helper's stdin only — then leave the clone to batch mode. Awaited through the blocking
    /// pool's runtime handle, because the URL is only known inside the cloner closure.
    ///
    /// A facilitator clone and a remote that is not reached over SSH involve no key of this
    /// host's: nothing is settled. An operator nobody can resolve, or a host with no prompt asker,
    /// settles failing fast — a key without a passphrase still settles, a locked one refuses the
    /// start naming the key.
    pub(crate) async fn settle_the_key(
        &self,
        fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
        git_url: &str,
    ) -> Result<(), Status> {
        if self.facilitator_ssh_command.is_some() || !is_ssh_url(git_url) {
            return Ok(());
        }
        let Some(destination) = SshDestination::of_git_url(git_url) else {
            return Ok(());
        };
        // Where the OS user's agent is. "Looked, found none" is not a refusal here: a key without
        // a passphrase needs no agent, and a locked one is refused by the settle, naming the
        // missing agent. A lookup that could not be made is the daemon's own fault, and is.
        let agent_socket = match self.agents.socket_for(&self.os_user) {
            Ok(socket) => socket,
            Err(reason) => {
                let status = Status::unavailable(format!(
                    "the daemon could not look for {}'s ssh-agent: {reason}",
                    self.os_user
                ));
                self.record_failure(status.clone());
                return Err(status);
            }
        };
        let mut shell =
            OsUserShell::new(self.os_user.clone(), self.spawn_backend.clone(), fs.clone());
        if let Some(socket) = agent_socket {
            shell = shell.with_agent_socket(socket);
        }
        let operator = (self.user_resolver)(&self.session_token);
        let prompting = match (&self.askpass, operator.as_deref()) {
            (Some(askpass), Some(operator)) => KeyPrompting::AskOperator {
                operator,
                asker: askpass.as_ref(),
                wait: PromptWait::AtStart,
                context: PromptContext {
                    // The clone is a step of a start whose session does not exist yet.
                    session_id: None,
                    operation: KeyOperation::Clone,
                },
            },
            _ => KeyPrompting::FailFast,
        };
        let loading = KeyLoading {
            lifetime: self.lifetime,
            site: KeySite::DaemonHost {
                askpass: resolve_askpass_path(),
            },
        };
        self.key_settler
            .settle_key(&shell, &destination, prompting, &loading)
            .await
            .map(|_| ())
            .map_err(|refusal| {
                let status = refusal.status();
                self.record_failure(status.clone());
                status
            })
    }

    /// Plan the clone of `git_url`, or say why none may start. The reason is also kept for
    /// [`Self::take_failure`].
    pub(crate) fn plan(&self, git_url: &str) -> Result<PlannedClone, String> {
        self.decide(git_url).map_err(|status| {
            let message = status.message.clone();
            self.record_failure(status);
            message
        })
    }

    fn decide(&self, git_url: &str) -> Result<PlannedClone, Status> {
        if let Some(ssh_command) = &self.facilitator_ssh_command {
            let facilitator = ClonePlan::Facilitator {
                ssh_command: ssh_command.clone(),
            };
            return Ok(PlannedClone::plain(facilitator.environment()));
        }
        // An HTTPS (or local) remote involves no key of this host's. An SSH remote runs in batch
        // mode: its key was settled (`Self::settle_the_key`) before this plan, so its ssh asks
        // nobody and finds the key in the agent. Without an agent to point it at, a key without a
        // passphrase still works.
        if !is_ssh_url(git_url) {
            return Ok(PlannedClone::plain(BTreeMap::new()));
        }
        let mut ssh = CloneSshEnv::in_batch_mode();
        if let Ok(Some(socket)) = self.agents.socket_for(&self.os_user) {
            ssh = ssh.agent_socket(socket);
        }
        Ok(PlannedClone::plain(ClonePlan::Ssh(ssh).environment()))
    }
}

#[cfg(test)]
mod tests {
    use std::path::PathBuf;

    use tddy_daemon_kernel::SessionUserResolver;
    use tddy_host_service_api::api::agent_sockets::AgentSocketResolver;

    use super::*;

    const SSH_REMOTE: &str = "git@github.com:uppin/tddy-coder.git";

    struct AgentAt(&'static str);

    impl AgentSocketResolver for AgentAt {
        fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
            Ok(Some(PathBuf::from(self.0)))
        }
    }

    struct LookupThatFails;

    impl AgentSocketResolver for LookupThatFails {
        fn socket_for(&self, _os_user: &str) -> Result<Option<PathBuf>, String> {
            Err("passwd database did not answer".to_string())
        }
    }

    fn the_operator_is_ada() -> SessionUserResolver {
        Arc::new(|_| Some("ada".to_string()))
    }

    /// The settler of a suite whose clones never get as far as settling a key.
    struct NeverSettles;

    #[async_trait::async_trait]
    impl KeySettler for NeverSettles {
        async fn settle_key(
            &self,
            _shell: &dyn tddy_remote_shell::RemoteShell,
            destination: &SshDestination,
            _prompting: KeyPrompting<'_>,
            _loading: &KeyLoading,
        ) -> Result<tddy_ssh_key_api::api::GitKey, tddy_ssh_key_api::api::KeyRefusal> {
            panic!("no clone of this suite settles a key, yet {destination:?} was asked");
        }
    }

    fn a_planner_over(agents: impl AgentSocketResolver + 'static) -> ClonePlanner {
        ClonePlanner::new(
            None,
            None,
            Arc::new(NeverSettles),
            CloneRequester {
                os_user: "mantas",
                user_resolver: the_operator_is_ada(),
                session_token: "token",
            },
            SpawnBackendChoice::ForkedWorker,
            KeyLifetime::default(),
        )
        .with_host_probes(Arc::new(agents))
    }

    /// `#key-unlock` 1/7: the key is settled before the clone, so the clone itself asks nobody.
    #[tokio::test]
    async fn a_host_with_an_agent_clones_in_batch_mode_with_no_askpass_helper_or_token() {
        // Given an OS user whose agent is found, cloning over ssh
        let planner = a_planner_over(AgentAt("/run/user/1000/ssh-agent.socket"));

        // When the clone is planned
        let planned = planner.plan(SSH_REMOTE).expect("planned");

        // Then ssh runs in batch mode through that agent, and no helper, URL or token is handed to
        // the clone
        assert!(planned.env()["GIT_SSH_COMMAND"].contains("-o BatchMode=yes"));
        assert_eq!(
            planned.env()["SSH_AUTH_SOCK"],
            "/run/user/1000/ssh-agent.socket"
        );
        let prompting: Vec<&String> = planned
            .env()
            .keys()
            .filter(|key| key.starts_with("SSH_ASKPASS") || key.starts_with("TDDY_ASKPASS"))
            .collect();
        assert_eq!(prompting, Vec::<&String>::new());
    }

    #[tokio::test]
    async fn a_lookup_that_could_not_be_made_is_not_reported_as_a_missing_agent() {
        // Given the daemon's agent lookup failing for reasons of its own
        let planner = a_planner_over(LookupThatFails);

        // When the clone's key is settled
        let refused = planner
            .settle_the_key(&tddy_fs_testing::disk_fs(), SSH_REMOTE)
            .await
            .expect_err("the lookup failed");

        // Then the start says the lookup could not be made — the daemon's own fault, not "no
        // ssh-agent is reachable", which would send the operator to start one
        assert_eq!(refused.code(), tddy_rpc::Code::Unavailable);
        assert!(
            refused.message.contains("could not look"),
            "{}",
            refused.message
        );
        assert!(
            !refused.message.contains("no ssh-agent is reachable"),
            "{}",
            refused.message
        );
    }
}
