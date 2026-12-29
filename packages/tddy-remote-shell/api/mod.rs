//! The interface of `tddy-remote-shell`: the [`RemoteShell`] port, the [`SshShells`] port that opens
//! one, and the values a caller of the
//! port names — a command, its output, the argv a local PTY runs, the error a call fails with, and
//! the Coder credentials one transport is built from. No transport, no redaction, no I/O.

pub use tddy_remote_shell_contract::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCall,
    InteractiveCommand, InteractiveExit, RemoteCallId, RemoteCallOutcome, RemoteCallReport,
    RemoteCallSink, RemoteCallStart, RemoteShell, RemoteShellError, ShellAddress, ShellOutput,
    ShellStdin, StreamedExec, StreamedExit, UnreachableKind, DEFAULT_EXEC_DEADLINE,
};

mod coder;
mod ssh_shells;

pub use coder::{CoderCredentials, CoderWorkspaceRef};
pub use ssh_shells::SshShells;

/// The stable path of the target's own ssh agent, as a word for the **target's** shell to expand:
/// `$HOME` is the target login's home, never this host's.
pub const TDDY_AGENT_LINK: &str = "\"$HOME/.ssh/tddy-agent.sock\"";
