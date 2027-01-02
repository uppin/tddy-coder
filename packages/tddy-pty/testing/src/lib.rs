//! A test's [`PtySpawner`]: runs the test's program on a real pseudo-terminal of this host.
//!
//! A suite of a deep module may not depend on `tddy-pty`'s `NativePtySpawner`, so this is its own
//! small pump over the same contract. It keeps what those suites rely on:
//!
//! - the child's environment: [`PtyEnvBase`], no GitHub token variable, [`TERMINAL_VARIABLES`];
//! - `spawn failed: …` on the ready channel when the program is missing;
//! - the registry entry before the ready signal, the screen model sized with the PTY;
//! - output drained before the exit is reported, then the exit hook, then the registry removal;
//! - a cancel that kills the child and runs the hook; an `ExitCodeInOutput` read from the capture.
//!
//! No suite of a deep module adopts a terminal another process opened: that is a wiring test, over
//! the real spawner, and adopting here panics.

use std::io::{Read, Write};
use std::sync::mpsc as std_mpsc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use async_trait::async_trait;
use bytes::Bytes;
use portable_pty::{native_pty_system, CommandBuilder, MasterPty, PtySize};
use tddy_pty_contract::{
    PtyControl, PtyEnvBase, PtyExitHook, PtyReady, PtyRegistry, PtySpawnSpec, PtySpawner,
    DEFAULT_TERM_COLS, DEFAULT_TERM_ROWS, TERMINAL_VARIABLES,
};
use tddy_task_contract::{TaskBody, Tasks};
use tddy_task_handle::{TaskChannel, TaskContext, TaskHandle, TaskSpec, TaskStatus};
use tokio::sync::{mpsc, oneshot};

/// How long a child's exit waits for the rest of its output, when a process it left behind still
/// holds the terminal.
const READER_DRAIN_GRACE: Duration = Duration::from_secs(1);

/// The variables `gh` honours ahead of its own login: never inherited by a child.
const GITHUB_TOKEN_VARIABLES: [&str; 4] = [
    "GH_TOKEN",
    "GITHUB_TOKEN",
    "GH_ENTERPRISE_TOKEN",
    "GITHUB_ENTERPRISE_TOKEN",
];

/// Opens a test's terminals: a real pseudo-terminal of this host, running the program asked for.
pub fn a_pty_spawner() -> Arc<dyn PtySpawner> {
    Arc::new(ATestPtySpawner)
}

struct ATestPtySpawner;

#[async_trait]
impl PtySpawner for ATestPtySpawner {
    async fn spawn_with_exit_hook(
        &self,
        tasks: &dyn Tasks,
        pty_registry: &PtyRegistry,
        spec: PtySpawnSpec,
        ready_tx: oneshot::Sender<Result<PtyReady, String>>,
        exit_hook: Option<PtyExitHook>,
    ) -> Arc<TaskHandle> {
        let (channel, stdin_rx) = TaskChannel::pty("0", "pty");
        let task_spec = TaskSpec {
            kind: spec.kind.clone(),
            session_id: spec.session_id.clone(),
            channels: vec![channel],
            ..TaskSpec::default()
        };
        let body = ATerminal {
            spec,
            pty_registry: pty_registry.clone(),
            stdin_rx: stdin_rx.expect("pty channel must have stdin"),
            ready_tx,
            exit_hook,
        };
        tasks.spawn_with(Box::new(body), task_spec).await
    }

    #[cfg(unix)]
    async fn adopt_with_exit_hook(
        &self,
        _tasks: &dyn Tasks,
        _pty_registry: &PtyRegistry,
        _adopted: tddy_pty_contract::AdoptedPtySpec,
        _ready_tx: oneshot::Sender<Result<PtyReady, String>>,
        _exit_hook: Option<PtyExitHook>,
    ) -> Arc<TaskHandle> {
        panic!(
            "the test spawner adopts no terminal: a suite that does is a wiring test over \
             tddy-pty's NativePtySpawner"
        )
    }
}

struct ATerminal {
    spec: PtySpawnSpec,
    pty_registry: PtyRegistry,
    stdin_rx: mpsc::UnboundedReceiver<Bytes>,
    ready_tx: oneshot::Sender<Result<PtyReady, String>>,
    exit_hook: Option<PtyExitHook>,
}

#[async_trait]
impl TaskBody for ATerminal {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let Self {
            spec,
            pty_registry,
            stdin_rx,
            ready_tx,
            exit_hook,
        } = *self;
        let task_id = ctx.task_id();
        let cancel = ctx.cancel_token();
        let Some(output) = ctx.channel("0") else {
            return TaskStatus::Failed {
                message: "missing PTY channel".into(),
            };
        };
        let running = match start(&spec, stdin_rx, Arc::clone(&output)) {
            Ok(running) => running,
            Err(message) => {
                let _ = ready_tx.send(Err(message.clone()));
                return TaskStatus::Failed { message };
            }
        };
        ctx.register_child_pid(running.pid);
        pty_registry
            .insert(
                task_id.clone(),
                PtyControl {
                    master: Arc::clone(&running.master),
                    current_size: Arc::clone(&running.current_size),
                    capture: output.capture_arc(),
                    terminal_id: spec.terminal_id.clone(),
                    kind: spec.kind.clone(),
                },
            )
            .await;
        let _ = ready_tx.send(Ok(PtyReady {
            pid: running.pid,
            master: Arc::clone(&running.master),
            current_size: Arc::clone(&running.current_size),
        }));

        let pid = running.pid;
        let status = tokio::select! {
            _ = cancel.cancelled() => {
                kill(pid);
                TaskStatus::Cancelled
            }
            exited = running.exited => {
                let exited = exited.unwrap_or(TaskStatus::Failed {
                    message: "PTY exit monitor dropped".into(),
                });
                match &spec.exit_code_in_output {
                    Some(report) => report.read_from_capture(exited, &output.capture_arc()),
                    None => exited,
                }
            }
        };
        ctx.deregister_child_pid(pid);
        if let Some(hook) = exit_hook {
            hook(task_id.clone()).await;
        }
        pty_registry.remove(&task_id).await;
        status
    }
}

/// A started child and its terminal.
struct Running {
    pid: u32,
    master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    current_size: Arc<Mutex<PtySize>>,
    /// The child's status, once what it wrote has been read.
    exited: oneshot::Receiver<TaskStatus>,
}

/// Open a PTY, start `spec`'s program in it, and pump its output and input through `channel`.
fn start(
    spec: &PtySpawnSpec,
    stdin_rx: mpsc::UnboundedReceiver<Bytes>,
    channel: Arc<TaskChannel>,
) -> Result<Running, String> {
    if spec.argv.is_empty() {
        return Err("empty argv".into());
    }
    let size = PtySize {
        rows: DEFAULT_TERM_ROWS,
        cols: DEFAULT_TERM_COLS,
        pixel_width: 0,
        pixel_height: 0,
    };
    let pair = native_pty_system()
        .openpty(size)
        .map_err(|e| format!("openpty failed: {e}"))?;
    // The screen model is sized before the child can write.
    if let Ok(mut capture) = channel.capture_arc().lock() {
        capture.resize(size.rows, size.cols);
    }
    let master = Arc::new(Mutex::new(pair.master));
    // Reading starts before the child, so a program that exits at once loses nothing.
    let drained = read_into(&master, channel)?;
    let mut child = pair
        .slave
        .spawn_command(command(spec))
        .map_err(|e| format!("spawn failed: {e}"))?;
    let pid = child
        .process_id()
        .ok_or_else(|| "spawned child has no pid".to_string())?;

    let (child_gone_tx, child_gone_rx) = oneshot::channel();
    write_from(&master, stdin_rx, child_gone_rx)?;
    let (exited_tx, exited) = oneshot::channel();
    std::thread::spawn(move || {
        let status = match child.wait() {
            Ok(status) => match status.signal() {
                Some(signal) => TaskStatus::Failed {
                    message: format!("terminated by signal {signal}"),
                },
                None => TaskStatus::Completed {
                    exit_code: Some(status.exit_code() as i32),
                },
            },
            Err(e) => TaskStatus::Failed {
                message: format!("child wait error: {e}"),
            },
        };
        let _ = child_gone_tx.send(());
        // Ends when every holder of the terminal has closed it, or after the grace.
        let _ = drained.recv_timeout(READER_DRAIN_GRACE);
        let _ = exited_tx.send(status);
    });
    Ok(Running {
        pid,
        master,
        current_size: Arc::new(Mutex::new(size)),
        exited,
    })
}

/// Copy the terminal's output to `channel`. The returned receiver disconnects when it has ended.
fn read_into(
    master: &Arc<Mutex<Box<dyn MasterPty + Send>>>,
    channel: Arc<TaskChannel>,
) -> Result<std_mpsc::Receiver<()>, String> {
    let mut reader = master
        .lock()
        .map_err(|_| "the PTY master is poisoned".to_string())?
        .try_clone_reader()
        .map_err(|e| format!("openpty failed: {e}"))?;
    let (ended, drained) = std_mpsc::channel::<()>();
    std::thread::spawn(move || {
        let _ended = ended;
        let mut buffer = [0u8; 4096];
        while let Ok(read @ 1..) = reader.read(&mut buffer) {
            channel.write(Bytes::copy_from_slice(&buffer[..read]));
        }
    });
    Ok(drained)
}

/// Copy `stdin_rx` to the terminal until the child is gone.
fn write_from(
    master: &Arc<Mutex<Box<dyn MasterPty + Send>>>,
    mut stdin_rx: mpsc::UnboundedReceiver<Bytes>,
    mut child_gone: oneshot::Receiver<()>,
) -> Result<(), String> {
    let mut writer = master
        .lock()
        .map_err(|_| "the PTY master is poisoned".to_string())
        .and_then(|master| {
            tddy_pty_terminal::terminal_writer(master.as_ref()).map_err(|e| e.to_string())
        })?;
    let runtime = tokio::runtime::Handle::current();
    std::thread::spawn(move || {
        runtime.block_on(async {
            loop {
                tokio::select! {
                    input = stdin_rx.recv() => match input {
                        Some(bytes) if writer.write_all(&bytes).is_ok() => {}
                        _ => break,
                    },
                    _ = &mut child_gone => break,
                }
            }
        });
    });
    Ok(())
}

/// The command `spec` describes, over the environment its `env_base` names.
fn command(spec: &PtySpawnSpec) -> CommandBuilder {
    let mut command = CommandBuilder::new(&spec.argv[0]);
    command.args(&spec.argv[1..]);
    command.cwd(&spec.worktree_path);
    if spec.env_base == PtyEnvBase::Cleared {
        command.env_clear();
    }
    for name in GITHUB_TOKEN_VARIABLES {
        command.env_remove(name);
    }
    // A user's terminal may name another terminal in its `env`; an agent's `env` is the daemon's
    // base set, so this PTY's own description stands over it.
    if spec.env_base == PtyEnvBase::Inherited {
        set_terminal_variables(&mut command);
    }
    for (key, value) in &spec.env {
        command.env(key, value);
    }
    if spec.env_base == PtyEnvBase::Cleared {
        set_terminal_variables(&mut command);
    }
    command
}

fn set_terminal_variables(command: &mut CommandBuilder) {
    for (name, value) in TERMINAL_VARIABLES {
        command.env(name, value);
    }
}

/// Kill the child of a cancelled terminal.
#[cfg(unix)]
fn kill(pid: u32) {
    // SAFETY: `kill` signals a process id; a child already gone is `ESRCH`, which is ignored.
    unsafe {
        libc::kill(pid as i32, libc::SIGTERM);
        libc::kill(pid as i32, libc::SIGKILL);
    }
}

#[cfg(not(unix))]
fn kill(_pid: u32) {}
