//! The long-running task body that owns one language-server process for its whole
//! lifetime. Unlike a run-to-completion process body, it streams stdout/stdin
//! incrementally and never returns until cancelled, or the server stops being able to answer: it
//! exits, or closes its stdout. Either way the client is told, so that nobody waits on it.

use std::path::PathBuf;
use std::process::{ExitStatus, Stdio};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use tddy_task_api::api::{TaskBody, TaskContext, TaskStatus};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::process::{Child, Command};
use tokio::sync::{mpsc, oneshot};
use tokio::task::JoinHandle;

use crate::allowlist::LaunchSpec;
use crate::client::LspClient;
use crate::error::LspError;
use crate::spawn_observer::{ProcessOutcome, ProcessStart, ProcessToken, SpawnObserver};
use crate::stderr_tail::StderrTail;

/// The purpose a language server started by this crate is recorded under.
///
/// The value the JSONL sink reads to label a record `lsp` rather than `engine`.
const LANGUAGE_SERVER: &str = "language-server";

/// How long a wedged server is given to shut down gracefully before its child is
/// force-killed by this body (the registry provides a further SIGTERM→SIGKILL net).
const GRACEFUL_SHUTDOWN: Duration = Duration::from_millis(500);

/// How long a server that closed its stdout is given to exit before it is treated as stuck.
const EXIT_AFTER_OUTPUT: Duration = Duration::from_secs(5);

/// How long what an exited server wrote is waited for. Longer only if a process the server started
/// still holds the pipe.
const OUTPUT_DRAIN: Duration = Duration::from_secs(1);

/// Buffer size for streaming the server's stdout to subscribers.
const STDOUT_CHUNK: usize = 8192;

/// How many pieces of the server's stdout wait for the client to take them in. With that many
/// waiting the server's output is left in its pipe, so a server that writes faster than the client
/// reads is slowed down and nothing it wrote is lost.
const STDOUT_BACKLOG: usize = 256;

/// Buffer size for draining the server's stderr into the log.
const STDERR_CHUNK: usize = 8192;

/// Log target for what the server writes to stderr, so it is filterable apart from this crate's
/// own messages.
const STDERR_LOG_TARGET: &str = "tddy_lsp::server_body";

/// A [`TaskBody`] hosting a single language server. Once the `initialize` handshake
/// succeeds, an [`LspClient`] is handed back to the registry via `client_tx`.
pub struct LspServerBody {
    /// How to launch the server.
    pub spec: LaunchSpec,
    /// Workspace root the server operates on (its cwd / `rootUri`).
    pub root_dir: PathBuf,
    /// One-shot used to publish the initialized client back to the registry — or why the server
    /// never came up, so the registry can refuse in those words rather than as a bare exit.
    pub client_tx: oneshot::Sender<Result<Arc<LspClient>, LspError>>,
}

/// The body a registry with a [`SpawnObserver`] spawns: the same server, reporting through the
/// observer the registry holds.
///
/// A wrapper rather than a field on [`LspServerBody`], because that struct's fields are public and
/// built literally by callers that start a server with no host watching. The observer arrives at
/// [`LspServerBody::run_with`] as an argument instead.
pub(crate) struct ObservedServerBody {
    body: LspServerBody,
    observer: Option<Arc<dyn SpawnObserver>>,
}

impl ObservedServerBody {
    pub(crate) fn new(body: LspServerBody, observer: Option<Arc<dyn SpawnObserver>>) -> Self {
        Self { body, observer }
    }
}

#[async_trait]
impl TaskBody for ObservedServerBody {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let ObservedServerBody { body, observer } = *self;
        body.run_with(ctx, observer).await
    }
}

#[async_trait]
impl TaskBody for LspServerBody {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        // No observer: this body was spawned directly, as a caller that starts a server with no
        // host watching does.
        (*self).run_with(ctx, None).await
    }
}

impl LspServerBody {
    /// Run the server, reporting its start and its end to `observer` when there is one.
    async fn run_with(
        self,
        ctx: TaskContext,
        observer: Option<Arc<dyn SpawnObserver>>,
    ) -> TaskStatus {
        let LspServerBody {
            spec,
            root_dir,
            client_tx,
        } = self;

        // Spawn the child language server.
        let mut command = Command::new(&spec.program);
        command.args(&spec.args);
        for (key, value) in &spec.env {
            command.env(key, value);
        }
        // Only chdir into the root if it actually exists; a real workspace root does,
        // but callers may key servers by a logical root that is not a live directory.
        if root_dir.is_dir() {
            command.current_dir(&root_dir);
        }
        command
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped());

        let mut child = match command.spawn() {
            Ok(child) => child,
            Err(err) => {
                let message = format!(
                    "failed to spawn language server '{}': {}",
                    spec.program, err
                );
                // A program that is not there is the host's setup, not a server that died: the
                // caller is told so, rather than left to read the dropped channel as an exit.
                let refusal = if err.kind() == std::io::ErrorKind::NotFound {
                    LspError::ServerNotFound(format!("{}: {err}", spec.program))
                } else {
                    LspError::ServerNotStarted {
                        program: spec.program.clone(),
                        reason: format!("could not be spawned: {err}"),
                    }
                };
                let _ = client_tx.send(Err(refusal));
                return TaskStatus::Failed { message };
            }
        };

        // The server exists: report it before anything waits on it, so a start with no end is the
        // record of a server that never came back.
        let record = observer.as_ref().map(|observer| {
            let start = ProcessStart {
                purpose: LANGUAGE_SERVER,
                program: spec.program.clone(),
                args: spec.args.clone(),
                cwd: root_dir.is_dir().then(|| root_dir.clone()),
                env_names: spec.env.iter().map(|(name, _)| name.clone()).collect(),
                pid: child.id(),
                operation: None,
            };
            (Arc::clone(observer), observer.started(&start))
        });

        if let Some(pid) = child.id() {
            ctx.register_child_pid(pid);
        }

        let out_channel = match ctx.channel("0") {
            Some(channel) => channel,
            None => {
                let _ = child.start_kill();
                report_end(&record, child.wait().await);
                let _ = client_tx.send(Err(LspError::ServerNotStarted {
                    program: spec.program.clone(),
                    reason: "its task has no output channel".to_string(),
                }));
                return TaskStatus::Failed {
                    message: "language server task is missing its output channel".to_string(),
                };
            }
        };

        // Bridge an internal stdin queue to the child's stdin.
        let (stdin_tx, mut stdin_rx) = mpsc::unbounded_channel::<Bytes>();
        let child_stdin = child.stdin.take();
        let stdin_task = tokio::spawn(async move {
            let Some(mut stdin) = child_stdin else {
                return;
            };
            while let Some(chunk) = stdin_rx.recv().await {
                if stdin.write_all(&chunk).await.is_err() {
                    break;
                }
                if stdin.flush().await.is_err() {
                    break;
                }
            }
        });

        // Stream the child's stdout to the client and to channel subscribers incrementally. The
        // client has a queue of its own: a subscriber that falls behind misses output, which a
        // reader of framed messages cannot recover from.
        let (to_client, from_server) = mpsc::channel::<Bytes>(STDOUT_BACKLOG);
        let child_stdout = child.stdout.take();
        let out_for_reader = Arc::clone(&out_channel);
        let mut stdout_task = tokio::spawn(async move {
            let Some(mut stdout) = child_stdout else {
                return;
            };
            let mut buf = [0u8; STDOUT_CHUNK];
            loop {
                match stdout.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        let piece = Bytes::copy_from_slice(&buf[..n]);
                        out_for_reader.write(piece.clone());
                        // Refused once the client is gone; the server is still read to its end.
                        let _ = to_client.send(piece).await;
                    }
                    Err(_) => break,
                }
            }
        });

        // Drain the child's stderr into the log. Piping it without reading it fills the pipe
        // buffer (~64 KiB), at which point the server blocks mid-write and stops answering
        // requests — a diagnostic channel becoming a deadlock. It goes to the log rather than to
        // this process's stderr because a consumer of this crate may be speaking a protocol there.
        let child_stderr = child.stderr.take();
        let stderr_tail = Arc::new(Mutex::new(StderrTail::default()));
        let tail_of_the_reader = Arc::clone(&stderr_tail);
        let mut stderr_task = tokio::spawn(async move {
            let Some(mut stderr) = child_stderr else {
                return;
            };
            let mut buf = [0u8; STDERR_CHUNK];
            loop {
                match stderr.read(&mut buf).await {
                    Ok(0) => break,
                    Ok(n) => {
                        let text = String::from_utf8_lossy(&buf[..n]);
                        tail_of_the_reader.lock().unwrap().push(&text);
                        log::debug!(target: STDERR_LOG_TARGET, "{}", text.trim_end());
                    }
                    Err(_) => break,
                }
            }
        });

        // Complete the LSP handshake and publish the client to the registry. A child that exits before
        // it answers is refused at once, with how it ended: waiting out the request timeout would blame
        // a slow request for a server that had already gone.
        let root_uri = format!("file://{}", root_dir.display());
        let handshake = tokio::select! {
            biased;
            initialized = LspClient::initialize(
                stdin_tx,
                from_server,
                &root_uri,
                &spec,
            ) => Handshake::Answered(Box::new(initialized)),
            exit = child.wait() => Handshake::Exited(exit),
        };
        let client = match handshake {
            Handshake::Answered(answer) => match *answer {
                Ok(client) => {
                    client.follow_root(&spec, &root_dir, observer.clone());
                    Arc::new(client)
                }
                Err(err) => {
                    let _ = child.start_kill();
                    report_end(&record, child.wait().await);
                    stdin_task.abort();
                    stdout_task.abort();
                    stderr_task.abort();
                    let _ = client_tx.send(Err(LspError::ServerNotStarted {
                        program: spec.program.clone(),
                        reason: format!("the initialize handshake failed: {err}"),
                    }));
                    return TaskStatus::Failed {
                        message: format!("language server initialize failed: {err}"),
                    };
                }
            },
            Handshake::Exited(exit) => {
                stdin_task.abort();
                stdout_task.abort();
                stderr_task.abort();
                let refusal = match exit {
                    Ok(status) => {
                        report_end(&record, Ok(status));
                        LspError::ServerNotStarted {
                            program: spec.program.clone(),
                            reason: format!(
                                "exited before the initialize handshake completed ({status})"
                            ),
                        }
                    }
                    Err(err) => LspError::Io(format!("language server wait failed: {err}")),
                };
                let message = refusal.to_string();
                let _ = client_tx.send(Err(refusal));
                return TaskStatus::Failed { message };
            }
        };
        let _ = client_tx.send(Ok(Arc::clone(&client)));

        // Run until cancelled, or the server can no longer answer.
        let running = RunningServer {
            child: &mut child,
            stdout: &mut stdout_task,
            stderr: &mut stderr_task,
            stderr_tail: &stderr_tail,
            record: &record,
        };
        let (status, how) = running.until_it_is_let_go(&client, &ctx).await;
        client.server_ended(how);
        stdin_task.abort();
        stdout_task.abort();
        stderr_task.abort();
        status
    }
}

/// The observer watching a server's process, and what it calls that process.
type Record = Option<(Arc<dyn SpawnObserver>, ProcessToken)>;

/// A server that has come up: its process, and the tasks reading what it writes.
struct RunningServer<'a> {
    child: &'a mut Child,
    stdout: &'a mut JoinHandle<()>,
    stderr: &'a mut JoinHandle<()>,
    stderr_tail: &'a Mutex<StderrTail>,
    record: &'a Record,
}

impl RunningServer<'_> {
    /// Run until the host cancels the task or the server can no longer answer. Returns the status
    /// the task ends with, and what happened to the server, for whoever is still waiting on it.
    async fn until_it_is_let_go(
        mut self,
        client: &LspClient,
        ctx: &TaskContext,
    ) -> (TaskStatus, String) {
        match self.end(ctx).await {
            End::Cancelled => self.stopped_by_its_host(client).await,
            End::Exited(result) => self.exited(result, ctx).await,
            End::StoppedAnswering => self.stopped_for_not_answering().await,
        }
    }

    async fn end(&mut self, ctx: &TaskContext) -> End {
        let cancel = ctx.cancel_token();
        tokio::select! {
            _ = cancel.cancelled() => End::Cancelled,
            result = self.child.wait() => End::Exited(result),
            // Its stdout closes as it exits; a server that stays alive will never answer again.
            _ = &mut *self.stdout => {
                match tokio::time::timeout(EXIT_AFTER_OUTPUT, self.child.wait()).await {
                    Ok(result) => End::Exited(result),
                    Err(_) => End::StoppedAnswering,
                }
            }
        }
    }

    async fn stopped_by_its_host(self, client: &LspClient) -> (TaskStatus, String) {
        // Attempt graceful shutdown (bounded so a wedged server can't stall us), then ensure the
        // child is gone.
        let _ = tokio::time::timeout(GRACEFUL_SHUTDOWN, client.shutdown()).await;
        let _ = self.child.start_kill();
        report_end(self.record, self.child.wait().await);
        (
            TaskStatus::Cancelled,
            "it was stopped by its host".to_string(),
        )
    }

    async fn exited(
        self,
        result: std::io::Result<ExitStatus>,
        ctx: &TaskContext,
    ) -> (TaskStatus, String) {
        drained(self.stdout).await;
        drained(self.stderr).await;
        let words = self.stderr_tail.lock().unwrap().account();
        match result {
            Ok(exit) => {
                report_end(self.record, Ok(exit));
                let status = if ctx.is_cancelled() {
                    TaskStatus::Cancelled
                } else {
                    TaskStatus::Completed {
                        exit_code: exit.code(),
                    }
                };
                (status, format!("{exit}; {words}"))
            }
            Err(err) => {
                let message = format!("language server wait failed: {err}");
                let how = format!("{message}; {words}");
                (TaskStatus::Failed { message }, how)
            }
        }
    }

    async fn stopped_for_not_answering(self) -> (TaskStatus, String) {
        let _ = self.child.start_kill();
        report_end(self.record, self.child.wait().await);
        drained(self.stderr).await;
        let words = self.stderr_tail.lock().unwrap().account();
        let message = "language server closed its stdout while still running".to_string();
        let how = format!("it closed its stdout while still running, and was stopped; {words}");
        (TaskStatus::Failed { message }, how)
    }
}

/// Why a server that had come up is being let go.
enum End {
    /// The host cancelled the task.
    Cancelled,
    /// The process ended on its own.
    Exited(std::io::Result<ExitStatus>),
    /// It closed its stdout and went on running.
    StoppedAnswering,
}

/// Wait, for a bounded time, until `reader` has read its stream to the end.
async fn drained(reader: &mut JoinHandle<()>) {
    if !reader.is_finished() {
        let _ = tokio::time::timeout(OUTPUT_DRAIN, reader).await;
    }
}

/// How the handshake ended: the server answered `initialize`, or its child exited before it did.
///
/// The answer is boxed so the enum is no larger than its `Exited` arm.
enum Handshake {
    Answered(Box<Result<LspClient, LspError>>),
    Exited(std::io::Result<ExitStatus>),
}

/// Tell the observer how the child ended, when one is watching and the wait produced a status.
fn report_end(record: &Record, status: std::io::Result<ExitStatus>) {
    if let (Some((observer, token)), Ok(status)) = (record, status) {
        observer.ended(*token, &outcome_of(status));
    }
}

/// How a process ended, from the status it was waited on with.
fn outcome_of(status: ExitStatus) -> ProcessOutcome {
    #[cfg(unix)]
    {
        use std::os::unix::process::ExitStatusExt;
        if let Some(signal) = status.signal() {
            return ProcessOutcome::Signalled { signal };
        }
    }
    ProcessOutcome::Exited {
        code: status.code().unwrap_or(-1),
    }
}
