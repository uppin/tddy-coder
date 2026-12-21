//! A shell whose every command finds the target's own ssh agent at one stable path
//! (`#target-key` 1/3).
//!
//! A target session that does not forward the operator's agent uses the target's agent instead.
//! That agent's socket can live at different paths: the login's `SSH_AUTH_SOCK`, a systemd user
//! socket, a hand-started `~/.ssh/agent.sock`. And a tmux pane keeps whatever value it started
//! with. So the session never names the socket itself:
//! - the key check (`tddy_agent_launch::target_git_key`) keeps [`TDDY_AGENT_LINK`] pointed at
//!   whichever agent it found;
//! - every command run through a [`PinnedAgentShell`] is told `SSH_AUTH_SOCK` is that link.
//!
//! One-shot commands (the clone, git, probes), streamed ones (git packs) and the interactive one
//! (the agent, its tabs, a re-attach) are all covered. A tmux session created by an interactive
//! command takes the variable through tmux's default `update-environment`, so its panes keep
//! working when the link is repointed after a host restart.

use std::sync::Arc;

use async_trait::async_trait;

use crate::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCall,
    InteractiveCommand, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};

/// The stable path of the target's own ssh agent, as a word for the **target's** shell to expand:
/// `$HOME` is the target login's home, never this host's.
pub const TDDY_AGENT_LINK: &str = "\"$HOME/.ssh/tddy-agent.sock\"";

/// `command`, told that the ssh agent is at [`TDDY_AGENT_LINK`]:
///
/// ```text
/// SSH_AUTH_SOCK="$HOME/.ssh/tddy-agent.sock"; export SSH_AUTH_SOCK; <command>
/// ```
pub fn command_with_pinned_agent(command: &str) -> String {
    format!("SSH_AUTH_SOCK={TDDY_AGENT_LINK}; export SSH_AUTH_SOCK; {command}")
}

/// `inner`, with every command it runs told the target's agent is at [`TDDY_AGENT_LINK`]
/// ([`command_with_pinned_agent`]).
///
/// Its address and its forwarding choice are its inner shell's. It wraps a shell that does
/// **not** forward: a forwarded agent is the connection's own `SSH_AUTH_SOCK`, and pinning would
/// hide it.
#[derive(Clone)]
pub struct PinnedAgentShell {
    inner: Arc<dyn RemoteShell>,
}

impl PinnedAgentShell {
    pub fn new(inner: Arc<dyn RemoteShell>) -> Self {
        Self { inner }
    }
}

#[async_trait]
impl RemoteShell for PinnedAgentShell {
    fn address(&self) -> ShellAddress {
        self.inner.address()
    }

    fn agent_forwarding(&self) -> AgentForwarding {
        self.inner.agent_forwarding()
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.inner.exec(pinned(request)).await
    }

    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        self.inner.exec_observed(pinned(request), observer).await
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        self.inner
            .exec_streamed(&command_with_pinned_agent(command))
            .await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.inner.interactive(&command_with_pinned_agent(command))
    }

    fn interactive_call(&self, command: &str) -> (InteractiveCommand, Option<InteractiveCall>) {
        self.inner
            .interactive_call(&command_with_pinned_agent(command))
    }

    async fn read_file(&self, path: &str) -> Result<Vec<u8>, RemoteShellError> {
        self.inner.read_file(path).await
    }

    async fn write_file(
        &self,
        path: &str,
        bytes: &[u8],
        mode: FileMode,
    ) -> Result<(), RemoteShellError> {
        self.inner.write_file(path, bytes, mode).await
    }
}

/// `request`, its command told where the target's agent is.
fn pinned(mut request: ExecRequest) -> ExecRequest {
    request.command = command_with_pinned_agent(&request.command);
    request
}
