//! The daemon host, as a session's OS user, behind the remote-shell port (`#key-unlock` 1/7).
//!
//! The key loader (`tddy-ssh-key`) checks and loads a key through a `RemoteShell`, so one loader
//! serves a target and the daemon host alike. On the daemon host the key and the agent are the
//! session's OS user's: every command runs **as that user**, through the daemon's spawn backend —
//! the forked spawn worker, or the supervisor's relayed spawn when one is brokering (the tool must
//! then sit under the supervisor's `exec_roots`). Nothing runs as the daemon's own user.

use std::path::PathBuf;

use async_trait::async_trait;
use tddy_remote_shell::{
    ExecOutput, ExecRequest, InteractiveCommand, RemoteShell, RemoteShellError, ShellAddress,
    StreamedExec,
};

use crate::supervisor_client::SpawnBackendChoice;

/// Commands on the daemon host, run as `os_user` through `backend`.
#[derive(Debug, Clone)]
pub struct OsUserShell {
    os_user: String,
    backend: SpawnBackendChoice,
    agent_socket: Option<PathBuf>,
}

impl OsUserShell {
    /// A shell running as `os_user` through `backend`.
    #[must_use]
    pub fn new(os_user: impl Into<String>, backend: SpawnBackendChoice) -> Self {
        Self {
            os_user: os_user.into(),
            backend,
            agent_socket: None,
        }
    }

    /// Every command sees `SSH_AUTH_SOCK=<socket>`: the user's agent, as the daemon resolved it
    /// (`clone_ssh_env::agent_socket_for`).
    #[must_use]
    pub fn with_agent_socket(mut self, socket: impl Into<PathBuf>) -> Self {
        self.agent_socket = Some(socket.into());
        self
    }
}

#[async_trait]
impl RemoteShell for OsUserShell {
    /// `os-user:<name>`.
    fn address(&self) -> ShellAddress {
        // TODO(agent-key-loader): implement
        let _ = &self.os_user;
        todo!("agent-key-loader: OsUserShell::address")
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        // TODO(agent-key-loader): implement — `sh -c <command>` as the OS user, stdin from the
        // request, within its deadline.
        let _ = (request, &self.backend, &self.agent_socket);
        todo!("agent-key-loader: OsUserShell::exec")
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        // TODO(agent-key-loader): implement — `ssh-add`'s passphrase travels on this stdin only.
        let _ = command;
        todo!("agent-key-loader: OsUserShell::exec_streamed")
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        // TODO(agent-key-loader): implement
        let _ = command;
        todo!("agent-key-loader: OsUserShell::interactive")
    }
}
