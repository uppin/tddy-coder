//! A remote shell that reports every call it makes: what the start of a session on a target did
//! there, as a log (`#coder-start` 8/10).
//!
//! [`RecordedShell`] wraps any [`RemoteShell`] and tells a [`RemoteCallSink`] about each
//! [`RemoteShell::exec`] when it ends: the target, the caller's command (truncated, credentials
//! scrubbed), how long it took, and how it ended. The call itself is unchanged.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::{Duration, Instant};

use async_trait::async_trait;

use crate::redact::{command_head, scrub_credentials, tail, STDERR_TAIL_CHARS};
use crate::{
    ExecObserver, ExecOutput, ExecRequest, InteractiveCommand, RemoteShell, RemoteShellError,
    ShellAddress, StreamedExec,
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

/// An interactive call a [`RecordedShell`] has told its sink of as started, still to be reported
/// (`#start-tab` 2/8).
///
/// [`RemoteShell::interactive_call`] hands it out with the [`InteractiveCommand`] it records: the
/// command runs in a client the shell does not own, so its caller — who judges how the command
/// started — settles it with the outcome it judged, once.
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

/// `inner`, reporting each of its calls to `sink`.
pub struct RecordedShell {
    inner: Arc<dyn RemoteShell>,
    sink: Arc<dyn RemoteCallSink>,
}

/// The ids of this process's calls so far: `1` is the first call's.
static NEXT_CALL_ID: AtomicU64 = AtomicU64::new(1);

fn next_call_id() -> RemoteCallId {
    RemoteCallId(NEXT_CALL_ID.fetch_add(1, Ordering::Relaxed))
}

/// An [`ExecObserver`] that tells a [`RemoteCallSink`] each line under its call's id —
/// trimmed, scrubbed, cut to its tail — and forwards the raw line to one more observer.
struct ToSink<'a> {
    sink: &'a dyn RemoteCallSink,
    id: RemoteCallId,
    also: Option<&'a dyn ExecObserver>,
}

impl ExecObserver for ToSink<'_> {
    fn stderr_line(&self, line: &str) {
        self.sink.output(
            self.id,
            tail(&scrub_credentials(line.trim_end()), STDERR_TAIL_CHARS),
        );
        if let Some(also) = self.also {
            also.stderr_line(line);
        }
    }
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

    fn agent_forwarding(&self) -> crate::AgentForwarding {
        self.inner.agent_forwarding()
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.run(request, None).await
    }

    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        self.run(request, Some(observer)).await
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        self.inner.exec_streamed(command).await
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        self.inner.interactive(command)
    }

    fn interactive_call(&self, command: &str) -> (InteractiveCommand, Option<InteractiveCall>) {
        let recorded_command = command_head(command);
        let id = next_call_id();
        self.sink.started(RemoteCallStart {
            id,
            address: self.inner.address(),
            command: recorded_command.clone(),
        });
        let interactive = self.inner.interactive(command);
        let call = InteractiveCall {
            id,
            address: self.inner.address(),
            command: recorded_command,
            started: Instant::now(),
            sink: Arc::clone(&self.sink),
        };
        (interactive, Some(call))
    }
}

impl RecordedShell {
    /// Runs the call on `inner`, telling the sink when it starts, each line it writes and how
    /// it ended; the raw lines also reach `also`.
    async fn run(
        &self,
        request: ExecRequest,
        also: Option<&dyn ExecObserver>,
    ) -> Result<ExecOutput, RemoteShellError> {
        let command = command_head(&request.command);
        let id = next_call_id();
        self.sink.started(RemoteCallStart {
            id,
            address: self.inner.address(),
            command: command.clone(),
        });
        let started = Instant::now();
        let result = self
            .inner
            .exec_observed(
                request,
                &ToSink {
                    sink: self.sink.as_ref(),
                    id,
                    also,
                },
            )
            .await;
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
            id,
            address: self.inner.address(),
            command,
            duration: started.elapsed(),
            outcome,
            stderr_tail,
        });
        result
    }
}

/// A failed command's stderr, as a report keeps it: trimmed, scrubbed, cut to its tail.
fn stderr_of(stderr: &[u8]) -> String {
    tail(
        &scrub_credentials(String::from_utf8_lossy(stderr).trim()),
        STDERR_TAIL_CHARS,
    )
}
