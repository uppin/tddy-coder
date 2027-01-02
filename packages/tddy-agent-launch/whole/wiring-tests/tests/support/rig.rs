//! The whole clone, assembled from the real parts.
//!
//! Real: `ssh`, `sshd`, `ssh-agent`, the `tddy-askpass` binary, the daemon's askpass endpoint, the
//! prompt registry, the host keypair and the environment the production code composes for a clone.
//! Scripted: the operator, who answers the way a browser does. A clone runs the git `./test` names
//! (`TDDY_GIT_BIN`): the stub, except in the real-git interop set (`real_git_interop.rs`); ssh's own
//! behaviour is reached without git, through [`CloneRig::connect_the_way_a_clone_would`].

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::Duration;

use tddy_host_service::askpass::AskpassEndpoint;
use tddy_host_service::host_keypair::FileHostKeypair;
use tddy_host_service::host_prompts::{HostPromptRegistry, InMemoryHostPromptRegistry};
use tddy_spawn::clone_env::CloneSshEnv;

use super::operator::{an_operator_answering, ScriptedOperator};
use super::ssh_agent::{a_running_ssh_agent, AgentFixture};
use super::sshd::{git_head, SshdFixture};
use super::{built_binary, current_os_user};

/// The GitHub user whose session started the clone — the one a prompt is raised for.
pub const OPERATOR: &str = "ada";

/// How long a clone may take in a test before the test calls it a hang.
///
/// The thing under test is that a clone *returns*; without this bound a regression to the old
/// behaviour would stall the suite for the daemon's whole five-minute deadline.
pub const A_CLONE_THAT_HANGS: Duration = Duration::from_secs(60);

pub struct CloneRig {
    pub sshd: SshdFixture,
    pub agent: AgentFixture,
    pub operator: ScriptedOperator,
    connect_timeout: Duration,
    pub endpoint: Arc<AskpassEndpoint>,
    _keys: tempfile::TempDir,
    destinations: tempfile::TempDir,
}

/// A rig whose operator will type `answer` when asked for a passphrase.
pub async fn a_clone_rig(sshd: SshdFixture, answer: &'static str) -> CloneRig {
    let keys = tempfile::tempdir().expect("a directory for the host keypair");
    let keypair = Arc::new(FileHostKeypair::with_fs(
        keys.path(),
        tddy_fs_testing::disk_fs(),
    ));
    let prompts: Arc<dyn HostPromptRegistry> = Arc::new(InMemoryHostPromptRegistry::new());
    let operator = an_operator_answering(answer, OPERATOR, Arc::clone(&prompts), keypair.clone());
    let endpoint = AskpassEndpoint::new(prompts, keypair);
    CloneRig {
        sshd,
        agent: a_running_ssh_agent(),
        operator,
        connect_timeout: Duration::from_secs(5),
        endpoint: Arc::new(endpoint),
        _keys: keys,
        destinations: tempfile::tempdir().expect("a directory for the clones"),
    }
}

/// What a clone did.
pub struct CloneRun {
    pub destination: PathBuf,
    /// Git's exit status and its last lines on stderr, when it failed.
    pub outcome: Result<(), String>,
    /// What the server logged by the time the clone ended.
    server_log: String,
}

impl CloneRig {
    pub fn with_a_connect_timeout_of(mut self, timeout: Duration) -> Self {
        self.connect_timeout = timeout;
        self
    }

    /// Open the ssh connection a clone of the served repository would open, with the environment
    /// the daemon composes for a clone (batch mode, through the user's agent), and run `true` at
    /// the far end instead of a pack verb.
    ///
    /// No git runs on either side: git's part in a clone's ssh failures is to exec
    /// `$GIT_SSH_COMMAND [-p <port>] <host> <verb>` and pass ssh's exit status and stderr on, so
    /// running that same command proves what the environment makes ssh do — refuse an unknown host
    /// key, give up on a silent host, fail a rejected key, or authenticate through the agent.
    pub async fn connect_the_way_a_clone_would(&self, url: &str) -> SshConnection {
        let env = self.batch_mode_env(self.agent.socket());
        let ssh_command = env
            .iter()
            .find(|(name, _)| name == "GIT_SSH_COMMAND")
            .map(|(_, value)| value.clone())
            .expect("a clone's environment names its ssh command");
        let destination =
            tddy_ssh_key::SshDestination::of_git_url(url).expect("the URL is reached over ssh");
        let mut ssh = tokio::process::Command::new("sh");
        ssh.arg("-c")
            .arg(format!("{ssh_command} \"$@\""))
            .arg("ssh")
            .args(&destination.options)
            .arg(&destination.host)
            .arg("true")
            .envs(
                env.iter()
                    .map(|(name, value)| (name.as_str(), value.as_str())),
            )
            .stdin(std::process::Stdio::null())
            .kill_on_drop(true);
        let output = tokio::time::timeout(A_CLONE_THAT_HANGS, ssh.output())
            .await
            .expect("ssh returned instead of waiting for a passphrase nobody can type")
            .expect("ssh runs");
        SshConnection {
            outcome: if output.status.success() {
                Ok(())
            } else {
                Err(String::from_utf8_lossy(&output.stderr).into_owned())
            },
        }
    }
}

/// What opening a clone's ssh connection did.
pub struct SshConnection {
    pub outcome: Result<(), String>,
}

impl SshConnection {
    /// ssh authenticated and ran the remote command.
    pub fn succeeded(&self) -> bool {
        self.outcome.is_ok()
    }

    /// What ssh failed with. Panics when it connected.
    pub fn failure(&self) -> &str {
        match &self.outcome {
            Err(stderr) => stderr,
            Ok(()) => panic!("the ssh connection was expected to fail but authenticated"),
        }
    }
}

impl CloneRun {
    /// Panics unless the clone's checkout is at `commit`, naming what git and the server said.
    #[track_caller]
    pub fn assert_checked_out_at(&self, commit: &str) {
        if let Err(error) = &self.outcome {
            panic!(
                "the clone failed: {error}\n-- the server's log --\n{}",
                self.server_log
            );
        }
        assert_eq!(git_head(&self.destination), commit);
    }

    /// The error the clone ended with. Panics when it succeeded, naming what it did instead.
    pub fn failure(&self) -> &str {
        match &self.outcome {
            Err(error) => error,
            Ok(()) => panic!(
                "the clone into {} was expected to fail but completed",
                self.destination.display()
            ),
        }
    }
}

// -- the key loader (`#key-unlock` 1/7): settle first, then clone in batch mode ------------------

/// The session the clone is the start of.
pub const SESSION: &str = "s-1";

/// What settling the key and then cloning did.
pub struct SettledClone {
    pub settled: Result<tddy_ssh_key::GitKey, tddy_ssh_key::KeyRefusal>,
    /// The clone, run only when the key settled.
    pub run: Option<CloneRun>,
}

/// What settling the key and then opening the clone's ssh connection did.
pub struct SettledConnection {
    pub settled: Result<tddy_ssh_key::GitKey, tddy_ssh_key::KeyRefusal>,
    /// The connection, opened only when the key settled.
    pub connection: Option<SshConnection>,
}

impl SettledConnection {
    /// The key settled and ssh authenticated with it.
    pub fn connected(&self) -> bool {
        self.connection
            .as_ref()
            .is_some_and(SshConnection::succeeded)
    }
}

impl SettledClone {
    /// Panics unless the clone's checkout is at `commit`, naming what git and the server said.
    #[track_caller]
    pub fn assert_checked_out_at(&self, commit: &str) {
        match &self.run {
            Some(run) => run.assert_checked_out_at(commit),
            None => panic!("nothing was cloned: the key settled as {:?}", self.settled),
        }
    }

    /// Why the key was refused. Panics when it settled, naming what it settled as.
    pub fn refusal(&self) -> &tddy_ssh_key::KeyRefusal {
        match &self.settled {
            Err(refusal) => refusal,
            Ok(key) => panic!("the key was expected to be refused but settled as {key:?}"),
        }
    }
}

impl CloneRig {
    /// Settle the clone's key as the production start does — on this host, as the current OS
    /// user, through the user's agent, asking the operator through the daemon's own host prompts —
    /// then clone in batch mode.
    pub async fn settle_then_clone(&self, name: &str) -> SettledClone {
        self.settle_then_clone_through(self.agent.socket(), name)
            .await
    }

    /// [`Self::settle_then_clone`] with the user's agent at `agent_socket`.
    pub async fn settle_then_clone_through(&self, agent_socket: &Path, name: &str) -> SettledClone {
        let url = self.sshd.clone_url();
        let settled = self.settle_through(agent_socket).await;
        if settled.is_err() {
            return SettledClone { settled, run: None };
        }
        let env = self.batch_mode_env(agent_socket);
        let run = self.clone_with_env(&url, name, env).await;
        SettledClone {
            settled,
            run: Some(run),
        }
    }

    /// Settle the clone's key as the production start does, through the user's agent at
    /// `agent_socket`.
    async fn settle_through(
        &self,
        agent_socket: &Path,
    ) -> Result<tddy_ssh_key::GitKey, tddy_ssh_key::KeyRefusal> {
        let shell = tddy_spawn::os_user_shell::OsUserShell::new(
            current_os_user(),
            tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            std::sync::Arc::new(tddy_fs_testing::DiskFs),
        )
        .with_agent_socket(agent_socket);
        let url = self.sshd.clone_url();
        let destination = tddy_ssh_key::SshDestination::of_git_url(&url)
            .expect("the fixture's URL is reached over SSH")
            .with_options(self.sshd.client_ssh_args());
        let prompting = tddy_ssh_key::KeyPrompting::AskOperator {
            operator: OPERATOR,
            asker: &*self.endpoint,
            wait: tddy_ssh_key::PromptWait::AtStart,
            context: tddy_ssh_key::PromptContext {
                session_id: Some(SESSION.to_string()),
                operation: tddy_ssh_key::KeyOperation::Clone,
            },
        };
        let loading = tddy_ssh_key::KeyLoading {
            lifetime: tddy_ssh_key::KeyLifetime::default(),
            site: tddy_ssh_key::KeySite::DaemonHost {
                askpass: built_binary("tddy-askpass"),
            },
        };
        tddy_ssh_key::settle_key_for_ssh_host(&shell, &destination, prompting, &loading).await
    }

    /// Settle the key as [`Self::settle_then_clone`] does, then open the ssh connection the clone
    /// would — without git (see [`Self::connect_the_way_a_clone_would`]).
    pub async fn settle_then_connect(&self) -> SettledConnection {
        let settled = self.settle_through(self.agent.socket()).await;
        if settled.is_err() {
            return SettledConnection {
                settled,
                connection: None,
            };
        }
        let connection = self
            .connect_the_way_a_clone_would(&self.sshd.clone_url())
            .await;
        SettledConnection {
            settled,
            connection: Some(connection),
        }
    }

    /// The environment the daemon composes for a clone whose key is settled: batch mode, through
    /// the user's agent at `agent_socket`.
    fn batch_mode_env(&self, agent_socket: &Path) -> Vec<(String, String)> {
        CloneSshEnv::in_batch_mode()
            .agent_socket(agent_socket)
            .ssh_args(self.sshd.client_ssh_args())
            .connect_timeout(self.connect_timeout)
            .into_env()
    }

    async fn clone_with_env(&self, url: &str, name: &str, env: Vec<(String, String)>) -> CloneRun {
        let destination = self.destinations.path().join(name);
        let (url, dest) = (url.to_string(), destination.clone());
        let clone = tokio::task::spawn_blocking(move || {
            let pairs: Vec<(&str, &str)> =
                env.iter().map(|(k, v)| (k.as_str(), v.as_str())).collect();
            tddy_spawn::spawner::clone_as_user_with_env(
                &tddy_workspace_bins::git_stub::git_program(),
                &tddy_fs_testing::DiskFs,
                &current_os_user(),
                &url,
                &dest,
                &pairs,
            )
            .map_err(|e| format!("{e:#}"))
        });
        let outcome = tokio::time::timeout(A_CLONE_THAT_HANGS, clone)
            .await
            .expect("the clone returned instead of waiting for a passphrase nobody can type")
            .expect("the clone task did not panic");
        CloneRun {
            destination,
            outcome,
            server_log: self.sshd.log(),
        }
    }
}

// -- the agent's git (`#key-unlock` 4/7): the session's `ssh-key` handler, and git through the
// wrapper ---------------------------------------------------------------------------------------

#[allow(dead_code)] // each suite uses its own part of the rig
impl CloneRig {
    /// The handler the session's host binds for its agent's `ssh-key` requests, as the current OS
    /// user, through the user's agent, asking the operator through the daemon's own host prompts.
    pub fn the_sessions_ssh_key_handler(
        &self,
    ) -> tddy_agent_launch::session_ssh_key::SessionSshKeyHandler {
        tddy_agent_launch::session_ssh_key::SessionSshKeyHandler {
            key_settler: Arc::new(tddy_ssh_key::SshKeyLoader),
            fs: tddy_fs_testing::disk_fs(),
            owner: OPERATOR.to_string(),
            os_user: current_os_user(),
            session_id: SESSION.to_string(),
            backend: tddy_spawn::supervisor_client::SpawnBackendChoice::ForkedWorker,
            agent_socket: Some(self.agent.socket().to_path_buf()),
            asker: self.endpoint.clone(),
            loading: tddy_ssh_key::KeyLoading {
                lifetime: tddy_ssh_key::KeyLifetime::default(),
                site: tddy_ssh_key::KeySite::DaemonHost {
                    askpass: built_binary("tddy-askpass"),
                },
            },
        }
    }

    /// The request the wrapper sends for the fixture server: its host, and the options git's ssh is
    /// given for it.
    pub fn the_wrappers_request(&self) -> tddy_core::toolcall::SshKeyRequest {
        let destination = tddy_ssh_key::SshDestination::of_git_url(&self.sshd.clone_url())
            .expect("the fixture's URL is reached over SSH")
            .with_options(self.sshd.client_ssh_args());
        tddy_core::toolcall::SshKeyRequest {
            host: destination.host,
            options: destination.options,
        }
    }

    /// Clone the served repository the way a session's agent does: plain `git`, with
    /// `GIT_SSH_COMMAND` the wrapper and `TDDY_SOCKET` the session host's toolcall socket.
    pub async fn clone_as_the_agent_through(&self, socket: &Path, name: &str) -> CloneRun {
        let mut ssh_command = format!("{} git-ssh", built_binary("tddy-tools").display());
        for arg in self.sshd.client_ssh_args() {
            ssh_command.push_str(&format!(" '{arg}'"));
        }
        let env = vec![
            ("GIT_SSH_COMMAND".to_string(), ssh_command),
            ("GIT_TERMINAL_PROMPT".to_string(), "0".to_string()),
            ("TDDY_SOCKET".to_string(), socket.display().to_string()),
            (
                "SSH_AUTH_SOCK".to_string(),
                self.agent.socket().display().to_string(),
            ),
        ];
        self.clone_with_env(&self.sshd.clone_url(), name, env).await
    }
}
