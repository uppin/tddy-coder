//! The remote-shell double for tests, and the behaviour every transport is held to.
//!
//! A **library for tests**: `InMemoryShell`, a scriptable [`RemoteShell`](tddy_remote_shell_contract::RemoteShell)
//! double, and `contract::assert_behaves_like_a_remote_shell`, the contract suite every transport's
//! own suite drives. Both live on the port contract (`tddy-remote-shell-contract`) and the
//! redaction library, and on nothing that runs a command. The contract items are re-exported here
//! so a test names one crate for its imports.

pub mod contract;
pub mod in_memory;

pub use in_memory::{InMemoryShell, ScriptedStream, ShellCall};
pub use tddy_remote_shell_contract::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCall,
    InteractiveCommand, InteractiveExit, RemoteCallId, RemoteCallOutcome, RemoteCallReport,
    RemoteCallSink, RemoteCallStart, RemoteShell, RemoteShellError, ShellAddress, ShellOutput,
    ShellStdin, StreamedExec, StreamedExit, UnreachableKind, DEFAULT_EXEC_DEADLINE,
};
