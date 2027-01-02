//! The driver's worker thread. It owns the agent child and the `ClientSideConnection`; both are
//! `?Send`, so they stay on one thread with a current-thread runtime and a `LocalSet`. Requests
//! arrive as [`Command`]s over a channel, and each runs on its own local task, so the loop keeps
//! receiving while a prompt is in flight: a cancel reaches a turn that is still running.

use std::future::Future;
use std::os::unix::net::UnixStream;
use std::process::Stdio;
use std::rc::Rc;
use std::sync::atomic::{AtomicU32, Ordering};
use std::sync::Arc;
use std::task::{Context, Waker};

use agent_client_protocol as acp;
use tokio::io::{AsyncRead, AsyncWrite};
use tokio::sync::{mpsc, oneshot};
use tokio::task::{spawn_local, JoinHandle, LocalSet};
use tokio_util::compat::{Compat, TokioAsyncReadCompatExt, TokioAsyncWriteCompatExt};

use super::client::{DriverClient, Turns};
use super::session::AgentConnection;
use super::{
    AcpAgentCommand, AcpAgentHooks, AcpSession, AcpTurnEnd, AcpUpdateSink, OpenSession,
    PermissionHandler,
};
use crate::backend::BackendModels;
use crate::error::BackendError;
use tddy_workflow::sinks::ProgressSink;

/// Where a request's answer goes back.
pub(super) type Reply<T> = oneshot::Sender<Result<T, BackendError>>;

/// A request to the worker, carrying the channel its answer is sent on.
pub(super) enum Command {
    OpenSession {
        open: OpenSession,
        reply: Reply<AcpSession>,
    },
    Prompt {
        session_id: String,
        prompt: String,
        updates: Option<AcpUpdateSink>,
        progress: Option<ProgressSink>,
        reply: Reply<AcpTurnEnd>,
    },
    Cancel {
        session_id: String,
        reply: Reply<()>,
    },
    ListModels {
        reply: Reply<BackendModels>,
    },
}

/// How the worker reaches its agent: a child it spawns and owns, or a connected stream to an agent
/// started elsewhere (a relayed spawn).
pub(super) enum AgentIo {
    Spawn(AcpAgentCommand),
    Relayed(UnixStream),
}

/// What the worker starts from: how to reach the agent, the handlers its requests use, the channel
/// its requests arrive on, and the places it reports back to its creator (whether the agent
/// started, and the child's pid).
pub(super) struct Setup {
    pub(super) fs: Arc<dyn tddy_fs_contract::Fs>,
    pub(super) io: AgentIo,
    pub(super) permissions: Arc<dyn PermissionHandler>,
    pub(super) hooks: Arc<dyn AcpAgentHooks>,
    pub(super) commands: mpsc::Receiver<Command>,
    pub(super) started: Started,
    pub(super) pid: Arc<AtomicU32>,
}

/// Where the worker reports whether its agent started.
type Started = std::sync::mpsc::SyncSender<Result<(), BackendError>>;
/// The agent's output, as the connection reads it.
type AgentReader = Compat<Box<dyn AsyncRead + Unpin>>;
/// The agent's input, as the connection writes it.
type AgentWriter = Compat<Box<dyn AsyncWrite + Unpin>>;
/// The child this worker owns: the signal that ends it, and the task that reaps it.
type OwnedChild = (oneshot::Sender<()>, JoinHandle<()>);
/// The agent's stdio, and the child behind it when this worker spawned one.
type AgentHalves = (AgentReader, AgentWriter, Option<OwnedChild>);

/// Everything the connection serves with, apart from the agent's stdio.
struct Conversation {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    permissions: Arc<dyn PermissionHandler>,
    hooks: Arc<dyn AcpAgentHooks>,
    commands: mpsc::Receiver<Command>,
    started: Started,
}

/// The worker thread's body: serve requests until the driver is dropped.
pub(super) fn run(setup: Setup) {
    let runtime = match tokio::runtime::Builder::new_current_thread()
        .enable_all()
        .build()
    {
        Ok(runtime) => runtime,
        Err(e) => {
            let _ = setup
                .started
                .send(Err(BackendError::InvocationFailed(format!(
                    "could not start the ACP driver runtime: {e}"
                ))));
            return;
        }
    };
    runtime.block_on(LocalSet::new().run_until(serve(setup)));
}

async fn serve(setup: Setup) {
    let Setup {
        fs,
        io,
        permissions,
        hooks,
        commands,
        started,
        pid,
    } = setup;
    let halves = match io {
        AgentIo::Relayed(stream) => relayed_halves(stream),
        AgentIo::Spawn(command) => spawned_halves(&command, pid),
    };
    let (reader, writer, child) = match halves {
        Ok(halves) => halves,
        Err(error) => {
            let _ = started.send(Err(error));
            return;
        }
    };
    let conversation = Conversation {
        fs,
        permissions,
        hooks,
        commands,
        started,
    };
    converse(reader, writer, conversation, child).await;
}

/// The two halves of a relayed agent's stream. No child here: the process runs where the stream
/// leads, and ends when it is closed.
fn relayed_halves(stream: UnixStream) -> Result<AgentHalves, BackendError> {
    let stream = stream
        .set_nonblocking(true)
        .and_then(|()| tokio::net::UnixStream::from_std(stream))
        .map_err(|e| {
            BackendError::InvocationFailed(format!("could not use the relayed agent stream: {e}"))
        })?;
    let (read, write) = stream.into_split();
    Ok((boxed_reader(read), boxed_writer(write), None))
}

/// Spawn the agent and take its stdio, recording its pid and handing it to a supervisor task.
fn spawned_halves(
    command: &AcpAgentCommand,
    pid: Arc<AtomicU32>,
) -> Result<AgentHalves, BackendError> {
    let mut child = spawn_agent(command)?;
    let (Some(child_pid), Some(stdin), Some(stdout)) =
        (child.id(), child.stdin.take(), child.stdout.take())
    else {
        return Err(BackendError::InvocationFailed(
            "the ACP agent started without its pid or stdio pipes".to_string(),
        ));
    };
    pid.store(child_pid, Ordering::SeqCst);
    let (end_child, child_ended) = oneshot::channel();
    let supervisor = spawn_local(supervise(child, child_ended, pid));
    let owned = Some((end_child, supervisor));
    Ok((boxed_reader(stdout), boxed_writer(stdin), owned))
}

fn boxed_reader(read: impl AsyncRead + Unpin + 'static) -> AgentReader {
    (Box::new(read) as Box<dyn AsyncRead + Unpin>).compat()
}

fn boxed_writer(write: impl AsyncWrite + Unpin + 'static) -> AgentWriter {
    (Box::new(write) as Box<dyn AsyncWrite + Unpin>).compat_write()
}

/// Run the ACP connection over `reader`/`writer` until every driver handle is gone, then end the
/// child (when this driver owns one) and wait until it is reaped.
async fn converse(
    reader: AgentReader,
    writer: AgentWriter,
    conversation: Conversation,
    child: Option<OwnedChild>,
) {
    let Conversation {
        fs,
        permissions,
        hooks,
        mut commands,
        started,
    } = conversation;
    let turns = Turns::new(fs);
    let client = DriverClient::new(turns.clone(), permissions);
    let (conn, io) = acp::ClientSideConnection::new(client, writer, reader, run_or_spawn);
    spawn_local(async move {
        let _ = io.await;
    });
    let agent = Rc::new(AgentConnection::new(conn, turns, hooks));
    let _ = started.send(Ok(()));

    while let Some(command) = commands.recv().await {
        dispatch(Rc::clone(&agent), command);
    }
    if let Some((end_child, supervisor)) = child {
        // Every driver handle is gone: end the child and wait until it is reaped.
        let _ = end_child.send(());
        let _ = supervisor.await;
    }
}

/// Start a future the connection spawns for one incoming message.
///
/// The library delivers an agent's `session/update` on a task of its own, while a prompt's response
/// wakes the prompt directly, so the turn could end before its last update was recorded. Polling the
/// future once here, at once, closes that gap: a notification handler completes on that poll, so the
/// update is recorded in the order the agent sent it, before the response that follows it. A future
/// still pending after the poll is handed to the local set, which polls it again with a real waker.
/// A future must tolerate a poll that finds nothing new, so the placeholder waker loses nothing.
fn run_or_spawn(fut: impl Future<Output = ()> + 'static) {
    let mut fut = Box::pin(fut);
    let mut cx = Context::from_waker(Waker::noop());
    if fut.as_mut().poll(&mut cx).is_pending() {
        spawn_local(fut);
    }
}

/// Run one request on its own local task, so the loop returns to receiving at once.
fn dispatch(agent: Rc<AgentConnection>, command: Command) {
    spawn_local(async move {
        match command {
            Command::OpenSession { open, reply } => {
                let _ = reply.send(agent.open_session(open).await);
            }
            Command::Prompt {
                session_id,
                prompt,
                updates,
                progress,
                reply,
            } => {
                let _ = reply.send(agent.prompt(session_id, prompt, updates, progress).await);
            }
            Command::Cancel { session_id, reply } => {
                let _ = reply.send(agent.cancel(session_id).await);
            }
            Command::ListModels { reply } => {
                let _ = reply.send(agent.list_models().await);
            }
        }
    });
}

/// Hold the child until the driver ends it, or until it exits on its own. Either way the child is
/// reaped before this returns, and the pid is cleared.
async fn supervise(
    mut child: tokio::process::Child,
    ended: oneshot::Receiver<()>,
    pid: Arc<AtomicU32>,
) {
    let child_pid = child.id();
    tokio::select! {
        _ = child.wait() => {}
        _ = ended => {
            if let Err(e) = child.start_kill() {
                log::warn!("could not kill the ACP agent (pid {child_pid:?}): {e}");
            }
            let _ = child.wait().await;
        }
    }
    pid.store(0, Ordering::SeqCst);
}

/// Start the agent with its stdio piped. Its stderr is discarded, as the backends always had it.
fn spawn_agent(command: &AcpAgentCommand) -> Result<tokio::process::Child, BackendError> {
    let mut process = tokio::process::Command::new(&command.program);
    process.args(&command.args);
    crate::agent_env::apply_agent_child_env(process.as_std_mut(), &command.env);
    if let Some(cwd) = &command.cwd {
        process.current_dir(cwd);
    }
    process
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .kill_on_drop(true);
    process.spawn().map_err(|e| {
        if e.kind() == std::io::ErrorKind::NotFound {
            BackendError::BinaryNotFound(command.program.to_string_lossy().into_owned())
        } else {
            BackendError::InvocationFailed(e.to_string())
        }
    })
}
