//! A remote shell that reports every call it makes: what the start of a session on a target did
//! there, as a log (`#coder-start` 8/10).
//!
//! [`RecordedShell`] wraps any [`RemoteShell`] and tells a [`RemoteCallSink`] about each
//! [`RemoteShell::exec`] when it ends: the target, the caller's command (truncated, credentials
//! scrubbed), how long it took, and how it ended. The call itself is unchanged. The values of a
//! call and the sink that hears of it are the contract's; what lives here is the shell that
//! tells.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use std::time::Instant;

use async_trait::async_trait;

use crate::redact::{command_head, scrub_credentials, tail, STDERR_TAIL_CHARS};
use crate::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, InteractiveCall, InteractiveCommand,
    RemoteCallId, RemoteCallOutcome, RemoteCallReport, RemoteCallSink, RemoteCallStart,
    RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};

/// The ids of this process's calls so far: `1` is the first call's.
static NEXT_CALL_ID: AtomicU64 = AtomicU64::new(1);

fn next_call_id() -> RemoteCallId {
    RemoteCallId(NEXT_CALL_ID.fetch_add(1, Ordering::Relaxed))
}

/// `inner`, reporting each of its calls to `sink`.
pub struct RecordedShell {
    inner: Arc<dyn RemoteShell>,
    sink: Arc<dyn RemoteCallSink>,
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

    fn agent_forwarding(&self) -> AgentForwarding {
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
        let call = InteractiveCall::begin(
            id,
            self.inner.address(),
            recorded_command,
            Arc::clone(&self.sink),
        );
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
