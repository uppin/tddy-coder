//! What a recording shell tells about each call it makes: the values of a call and the sink that
//! hears of it (`#coder-start` 8/10, `#start-tab` 2/8).
//!
//! The shell that does the telling is the recording transport beside this contract; here live only
//! what a call is made of and where it is reported.

use std::sync::Arc;
use std::time::{Duration, Instant};

use crate::ShellAddress;

/// How a recorded call ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteCallOutcome {
    /// The command ran and exited with `code`.
    Exited { code: i32 },
    /// The command was still running at its deadline and was stopped.
    TimedOut,
    /// The transport could not reach the target; nothing ran.
    Unreachable,
    /// An interactive call whose command started and keeps running: its caller judged it started
    /// (the agent outlived its startup window) and settled it while its client still runs
    /// (`#start-tab` 2/8).
    Attached,
}

/// Which call a [`RemoteCallStart`], a [`RemoteCallSink::output`] line and a [`RemoteCallReport`]
/// belong to: unique among the calls of this process, never `0`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub struct RemoteCallId(pub u64);

/// A call that has begun, as a [`RemoteCallSink`] is told of it before the command runs.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCallStart {
    pub id: RemoteCallId,
    pub address: ShellAddress,
    /// The caller's own command, truncated, credentials scrubbed — as [`RemoteCallReport::command`].
    pub command: String,
}

/// One finished call, as a [`RemoteCallSink`] is told of it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RemoteCallReport {
    /// The id the call's [`RemoteCallStart`] carried.
    pub id: RemoteCallId,
    pub address: ShellAddress,
    /// The caller's own command (never a transport's wrapper), truncated, credentials scrubbed.
    pub command: String,
    pub duration: Duration,
    pub outcome: RemoteCallOutcome,
    /// The tail of the command's stderr when the call failed; empty for a call that exited zero.
    pub stderr_tail: String,
}

/// Where a recording shell reports its calls.
///
/// A call is told as `started`, then any number of `output` lines while it runs, then `report` when
/// it ends — all three carrying the same [`RemoteCallId`].
pub trait RemoteCallSink: Send + Sync {
    /// A call has begun; nothing has run on the target yet.
    fn started(&self, call: RemoteCallStart) {
        let _ = call;
    }

    /// The running call `id` wrote `line` to its stderr: without its line ending, credentials
    /// scrubbed, cut to its last tail.
    fn output(&self, id: RemoteCallId, line: String) {
        let _ = (id, line);
    }

    /// The call ended.
    fn report(&self, call: RemoteCallReport);
}

/// An interactive call a recording shell has told its sink of as started, still to be reported
/// (`#start-tab` 2/8).
///
/// [`RemoteShell::interactive_call`](crate::RemoteShell::interactive_call) hands it out with the
/// [`InteractiveCommand`](crate::InteractiveCommand) it records: the command runs in a client the
/// shell does not own, so its caller — who judges how the command started — settles it with the
/// outcome it judged, once.
pub struct InteractiveCall {
    id: RemoteCallId,
    address: ShellAddress,
    command: String,
    started: Instant,
    sink: Arc<dyn RemoteCallSink>,
}

impl std::fmt::Debug for InteractiveCall {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("InteractiveCall")
            .field("id", &self.id)
            .field("address", &self.address)
            .field("command", &self.command)
            .finish_non_exhaustive()
    }
}

impl InteractiveCall {
    /// A call `sink` is told of as started now: `id`, `address` and `command` as they were
    /// reported, and the moment the report was made as the call's start.
    pub fn begin(
        id: RemoteCallId,
        address: ShellAddress,
        command: String,
        sink: Arc<dyn RemoteCallSink>,
    ) -> Self {
        Self {
            id,
            address,
            command,
            started: Instant::now(),
            sink,
        }
    }

    /// The id the call's [`RemoteCallStart`] carried.
    pub fn id(&self) -> RemoteCallId {
        self.id
    }

    /// Reports the call to its sink as ended with `outcome`, the time since it was told as started
    /// as its duration, and an empty stderr tail.
    pub fn settle(self, outcome: RemoteCallOutcome) {
        self.sink.report(RemoteCallReport {
            id: self.id,
            address: self.address.clone(),
            command: self.command.clone(),
            duration: self.started.elapsed(),
            outcome,
            stderr_tail: String::new(),
        });
    }
}
