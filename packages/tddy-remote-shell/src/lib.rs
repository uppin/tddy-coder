//! The remote-shell port: how the daemon runs something on a machine it does not serve.
//!
//! The port itself — the [`RemoteShell`] trait and the values its signature names — is the
//! contract of this crate (`tddy-remote-shell-contract`), re-exported through the crate's
//! [`api`]; the in-memory double of it is the `testing` part (`tddy-remote-shell-testing`). What
//! lives here are the transports: [`SshShell`] is the OpenSSH transport, and the only place this
//! workspace spawns `ssh` for a remote command. [`CoderShell`] is the Coder transport: a
//! workspace of a Coder deployment, reached through the `coder` CLI. [`LocalShell`] runs its
//! command on this host. A failure says which of four things happened ([`RemoteShellError`]).

mod child;
mod coder;
mod local;
mod pinned_agent;
mod recorded;
mod ssh;

pub use child::{run_to_end, stream, ChildOutput};
pub use coder::unreachable::classify_coder_failure;
pub use coder::{CoderCredentials, CoderShell, CoderWorkspaceRef};
pub use local::LocalShell;
pub use pinned_agent::{command_with_pinned_agent, PinnedAgentShell};
pub use recorded::RecordedShell;
pub use ssh::{OpenSshShells, SshShell};

// The interface: the `tddy_remote_shell_api` crate, built from the `api/` directory beside this
// file. The implementation depends on it and re-exports it.
pub use tddy_remote_shell_api::api;
pub use tddy_remote_shell_api::api::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCall,
    InteractiveCommand, InteractiveExit, RemoteCallId, RemoteCallOutcome, RemoteCallReport,
    RemoteCallSink, RemoteCallStart, RemoteShell, RemoteShellError, ShellAddress, ShellOutput,
    ShellStdin, SshShells, StreamedExec, StreamedExit, UnreachableKind, DEFAULT_EXEC_DEADLINE,
    TDDY_AGENT_LINK,
};

// The redaction helpers are their own library (`tddy-remote-shell-redact`); the crate keeps the
// `redact::` path and the root names its callers use.
pub use redact::{command_head, scrub_credentials, tail, STDERR_TAIL_CHARS};
use tddy_remote_shell_redact as redact;

// The trait's file-reading and file-writing default bodies quote paths for the target's shell.
use tddy_remote_shell_contract::shell_single_quote;

/// A transport that observes nothing: what a plain [`RemoteShell::exec`] observes with.
pub(crate) struct NoObserver;

impl ExecObserver for NoObserver {
    fn stderr_line(&self, _line: &str) {}
}

/// Splits a byte stream into whole lines for an [`ExecObserver`]: the line being read is ended on
/// `\n` — one trailing `\r` stripped, a pty's — and told; the stream's last, partial line is told
/// at the stream's end when it is not empty. `skip` names a line the transport wrote itself,
/// which is never told.
pub(crate) struct LineObserver {
    line: Vec<u8>,
    skip: Option<&'static str>,
}

impl LineObserver {
    pub(crate) fn new(skip: Option<&'static str>) -> Self {
        Self {
            line: Vec::new(),
            skip,
        }
    }

    /// Feeds the stream's next bytes through, telling every line they end.
    pub(crate) fn push(&mut self, bytes: &[u8], observer: &dyn ExecObserver) {
        for byte in bytes {
            if *byte == b'\n' {
                self.tell_line(observer);
            } else {
                self.line.push(*byte);
            }
        }
    }

    /// Ends the line being built at the stream's end, when the stream left one open.
    pub(crate) fn finish(&mut self, observer: &dyn ExecObserver) {
        if !self.line.is_empty() {
            self.tell_line(observer);
        }
    }

    fn tell_line(&mut self, observer: &dyn ExecObserver) {
        if self.line.last() == Some(&b'\r') {
            self.line.pop();
        }
        let its_own = self.skip.is_some_and(|skip| self.line == skip.as_bytes());
        if !its_own {
            observer.stderr_line(&String::from_utf8_lossy(&self.line));
        }
        self.line.clear();
    }
}
