//! Local PTY relay: spawn a command in a PTY (via the [`PtySpawner`] the caller hands in) and bridge its I/O to
//! the local stdin/stdout, with raw-mode and SIGWINCH resize handling.
//!
//! The task source is the [`TasksFactory`] the caller hands in — the wiring (the `pty-relay`
//! entry point's CLI) builds the registry, as every run that spawns tasks does.
//!
//! This replaces the standalone `portable-pty` usage that previously lived in
//! `tddy-tools/src/pty_relay.rs::run_local_pty`, so every PTY spawn in the repo now goes through
//! the shared `tddy-pty` port + `tddy-task` capture ring.

use std::path::PathBuf;

use anyhow::Result;
use bytes::Bytes;
use std::sync::Arc;
use tddy_pty_api::api::{PtyEnvBase, PtyReady, PtyRegistry, PtySpawnSpec, PtySpawner};
use tddy_task_api::api::{TaskHandle, TaskStatus, TasksFactory};
use tokio::io::{AsyncReadExt, AsyncWriteExt};

/// Spawn `argv` in a PTY inside `cwd` (with extra `env`) and relay its I/O to the local
/// stdin/stdout until the child exits. Resizes the PTY on local `SIGWINCH`.
///
/// `tasks` is the task source of this process, from the [`TasksFactory`] the wiring passes, and
/// `pty` is what spawns the child on a pseudo-terminal.
pub async fn run(
    argv: Vec<String>,
    cwd: PathBuf,
    env: Vec<(String, String)>,
    tasks: Arc<dyn TasksFactory>,
    pty: Arc<dyn PtySpawner>,
) -> Result<()> {
    if argv.is_empty() {
        anyhow::bail!("local_pty_relay: empty argv");
    }
    let (rows, cols) = crate::local_terminal::terminal_size();

    let (pty_registry, task, ready) = spawn_local_pty_task(argv, cwd, env, tasks, pty).await?;

    // Resize the PTY to the local terminal size now that we know it (the runtime spawns at the
    // default 24×220; the local terminal may be larger).
    pty_registry.resize(&task.id, rows, cols).await;

    let channel = task
        .channel("0")
        .ok_or_else(|| anyhow::anyhow!("missing PTY channel"))?;
    let stdin_sender = channel
        .stdin_sender()
        .ok_or_else(|| anyhow::anyhow!("PTY channel has no stdin"))?;
    let stdout_rx = channel.subscribe();

    let _raw = crate::local_terminal::RawMode::enable();

    // Output: PTY → local stdout.
    let stdout_pump = spawn_stdout_pump(stdout_rx);

    // Input: local stdin → PTY. Stops when stdin closes or the child has exited, so a blocked stdin
    // read cannot keep a sender clone alive after the command finishes.
    let stdin_status = task.status_watch();
    let (mut stdin_pump, resize_pump) =
        spawn_stdin_pump(pty_registry, &task, &stdin_sender, stdin_status);

    let mut status_watch = task.status_watch();
    let wait_for_child = async {
        while !status_watch.borrow().is_terminal() {
            if status_watch.changed().await.is_err() {
                break;
            }
        }
    };

    tokio::select! {
        _ = wait_for_child => {}
        _ = &mut stdin_pump => {}
    }

    drop(stdin_sender);
    stdin_pump.abort();
    stdout_pump.abort();
    resize_pump.abort();
    drop(ready);

    Ok(())
}

async fn spawn_local_pty_task(
    argv: Vec<String>,
    cwd: PathBuf,
    env: Vec<(String, String)>,
    tasks: Arc<dyn TasksFactory>,
    pty: Arc<dyn PtySpawner>,
) -> Result<(PtyRegistry, Arc<TaskHandle>, PtyReady)> {
    let registry = tasks.new_tasks();
    let pty_registry = PtyRegistry::new();
    let spec = PtySpawnSpec {
        argv,
        worktree_path: cwd,
        session_id: "local-pty-relay".to_string(),
        terminal_id: "local".to_string(),
        kind: "local".to_string(),
        env,
        env_base: PtyEnvBase::Inherited,
        exit_code_in_output: None,
    };
    let (ready_tx, ready_rx) = tokio::sync::oneshot::channel();
    let task = pty
        .spawn_with_exit_hook(&*registry, &pty_registry, spec, ready_tx, None)
        .await;
    let ready = ready_rx
        .await
        .map_err(|e| anyhow::anyhow!("ready signal dropped: {e}"))?
        .map_err(|e| anyhow::anyhow!("pty spawn failed: {e}"))?;
    Ok((pty_registry, task, ready))
}

fn spawn_stdin_pump(
    pty_registry: PtyRegistry,
    task: &Arc<TaskHandle>,
    stdin_sender: &tokio::sync::mpsc::UnboundedSender<Bytes>,
    mut stdin_status: tokio::sync::watch::Receiver<TaskStatus>,
) -> (tokio::task::JoinHandle<()>, tokio::task::JoinHandle<()>) {
    let stdin_pump = tokio::spawn({
        let stdin_sender = stdin_sender.clone();
        async move {
            let mut stdin = tokio::io::stdin();
            let mut buf = vec![0u8; 4096];
            loop {
                if stdin_status.borrow().is_terminal() {
                    break;
                }
                tokio::select! {
                    changed = stdin_status.changed() => {
                        if changed.is_err() || stdin_status.borrow().is_terminal() {
                            break;
                        }
                    }
                    res = stdin.read(&mut buf) => {
                        match res {
                            Ok(0) | Err(_) => break,
                            Ok(n) => {
                                if stdin_sender
                                    .send(Bytes::copy_from_slice(&buf[..n]))
                                    .is_err()
                                {
                                    break;
                                }
                            }
                        }
                    }
                }
            }
        }
    });

    // Resize: SIGWINCH → pty_registry.resize.
    let task_id = task.id.clone();
    let pty_registry_for_resize = pty_registry.clone();
    let resize_pump = tokio::spawn(async move {
        #[cfg(unix)]
        {
            use tokio::signal::unix::{signal, SignalKind};
            let mut sig = match signal(SignalKind::window_change()) {
                Ok(s) => s,
                Err(_) => return,
            };
            loop {
                if sig.recv().await.is_none() {
                    break;
                }
                let (r, c) = crate::local_terminal::terminal_size();
                pty_registry_for_resize.resize(&task_id, r, c).await;
            }
        }
        #[cfg(not(unix))]
        {
            std::future::pending::<()>().await;
        }
    });
    (stdin_pump, resize_pump)
}

fn spawn_stdout_pump(
    mut stdout_rx: tokio::sync::broadcast::Receiver<Bytes>,
) -> tokio::task::JoinHandle<()> {
    let stdout_pump = tokio::spawn({
        let mut stdout = tokio::io::stdout();
        async move {
            use tokio::sync::broadcast::error::RecvError;
            loop {
                match stdout_rx.recv().await {
                    Ok(bytes) => {
                        if stdout.write_all(&bytes).await.is_err() {
                            break;
                        }
                        let _ = stdout.flush().await;
                    }
                    Err(RecvError::Closed) => break,
                    Err(RecvError::Lagged(_)) => continue,
                }
            }
        }
    });
    stdout_pump
}
