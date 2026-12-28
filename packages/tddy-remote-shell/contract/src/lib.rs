//! The remote-shell port: the [`RemoteShell`] trait and the values its signature names.
//!
//! One trait, [`RemoteShell`], with three shapes of "run this there":
//!
//! - [`RemoteShell::exec`]: one command, optional stdin, a wall-clock deadline, its output and
//!   exit status back.
//! - [`RemoteShell::exec_streamed`]: a long-running command with its three pipes open
//!   ([`StreamedExec`]) — what a git pack verb needs.
//! - [`RemoteShell::interactive`]: the argv a **local** PTY runs to be the command's terminal
//!   ([`InteractiveCommand`]). The port opens no PTY of its own.
//!
//! A contract, not an `:api`: the in-memory shell of the `testing` part implements this trait,
//! and a library for tests may depend on a contract but not on an `:api`. The crate's `:api`
//! re-exports everything here, so callers reach the port through either.

mod address;
mod agent_forwarding;
mod call;
mod error;
mod interactive;
mod observer;
mod request;
mod shell;
mod streamed;

pub use address::{ShellAddress, DEFAULT_EXEC_DEADLINE};
pub use agent_forwarding::AgentForwarding;
pub use call::{
    InteractiveCall, RemoteCallId, RemoteCallOutcome, RemoteCallReport, RemoteCallSink,
    RemoteCallStart,
};
pub use error::{RemoteShellError, UnreachableKind};
pub use interactive::{FileMode, InteractiveCommand, InteractiveExit};
pub use observer::ExecObserver;
pub use request::{ExecOutput, ExecRequest};
pub use shell::{shell_single_quote, RemoteShell};
pub use streamed::{ShellOutput, ShellStdin, StreamedExec, StreamedExit};
