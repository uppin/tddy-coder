//! A remote shell that reports every call it makes: what the start of a session on a target did
//! there, as a log (`#coder-start` 8/10).
//!
//! [`RecordedShell`] wraps any [`RemoteShell`] and tells a [`RemoteCallSink`] about each
//! [`RemoteShell::exec`] when it ends: the target, the caller's command (truncated, credentials
//! scrubbed), how long it took, and how it ended. The call itself is unchanged.

use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;

use crate::redact::{command_head, scrub_credentials, tail, STDERR_TAIL_CHARS};
use crate::{
    ExecOutput, ExecRequest, InteractiveCommand, RemoteShell, RemoteShellError, ShellAddress,
    StreamedExec,
};

/// How a recorded call ended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoteCallOutcome {
    /// The command ran and exited with `code`.
    Exited { code: i32 },
    /// The command was still running at its deadline and was stopped.
    TimedOut,
    /// The transport could not reach the target; nothing ran.
    Unreachable,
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

/// Where a [`RecordedShell`] reports its calls.
///
/// A call is told as `started`, then any number of `output` lines while it runs, then `report` when
/// it ends — all three carrying the same [`RemoteCallId`].
pub trait RemoteCallSink: Send + Sync {
    /// A call has begun; nothing has run on the target yet.
    fn started(&self, call: RemoteCallStart) {
        let _ = call;
    }

    /// The running call `id` wrote `line` to its stderr: without its line ending, credentials
    /// scrubbed, cut to its last [`crate::redact`] tail.
    fn output(&self, id: RemoteCallId, line: String) {
        let _ = (id, line);
    }

    /// The call ended.
    fn report(&self, call: RemoteCallReport);
}

/// `inner`, reporting each of its calls to `sink`.
pub struct RecordedShell {
    inner: Arc<dyn RemoteShell>,
    sink: Arc<dyn RemoteCallSink>,
}

impl RecordedShell {
    pub fn new(inner: Arc<dyn RemoteShell>, sink: Arc<dyn RemoteCallSink>) -> Self {
        Self { inner, sink }
    }
}

#[async_trait]
impl RemoteShell for RecordedShell {
    fn address(&self) -> ShellAddress {
        self.inner.address()
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        let command = command_head(&request.command);
        let started = Instant::now();
        let result = self.inner.exec(request).await;
        let (outcome, stderr_tail) = match &result {
            Ok(output) => (
                RemoteCallOutcome::Exited {
                    code: output.status,
                },
                if output.status == 0 {
                    String::new()
                } else {
                    stderr_of(&output.stderr)
                },
            ),
            Err(RemoteShellError::TimedOut { .. }) => (RemoteCallOutcome::TimedOut, String::new()),
            Err(RemoteShellError::Unreachable { detail, .. }) => (
                RemoteCallOutcome::Unreachable,
                tail(&scrub_credentials(detail.trim()), STDERR_TAIL_CHARS),
            ),
            Err(RemoteShellError::Exited { status, stderr }) => (
                RemoteCallOutcome::Exited { code: *status },
                tail(&scrub_credentials(stderr.trim()), STDERR_TAIL_CHARS),
            ),
            Err(RemoteShellError::Spawn(message)) => (
                RemoteCallOutcome::Unreachable,
                tail(&scrub_credentials(message.trim()), STDERR_TAIL_CHARS),
            ),
        };
        self.sink.report(RemoteCallReport {
            // FIXME(n19 green): allocate a fresh id per call, tell `started` before the call and
            // forward each observed stderr line to `output` (changeset step 2).
            id: RemoteCallId(0),
            address: self.inner.address(),
            command,
            duration: started.elapsed(),
            outcome,
            stderr_tail,
        });
        result
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        self.inner.exec_streamed(command).await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.inner.interactive(command)
    }
}

/// A failed command's stderr, as a report keeps it: trimmed, scrubbed, cut to its tail.
fn stderr_of(stderr: &[u8]) -> String {
    tail(
        &scrub_credentials(String::from_utf8_lossy(stderr).trim()),
        STDERR_TAIL_CHARS,
    )
}
