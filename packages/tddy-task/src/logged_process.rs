//! A task body that runs one program and streams its stdout and stderr lines into the task's line
//! log as they are produced.
//!
//! It takes its environment from its caller — `env_clear` plus an explicit `env` — and adds
//! nothing, so a caller never inherits the daemon's environment by accident. It is not a git runner.
//!
//! Exit status `n` → `Completed { exit_code: Some(n) }`; a spawn failure → `Failed`; a cancel →
//! the process is terminated and the task ends `Cancelled`.

use std::sync::Arc;

use async_trait::async_trait;
use tokio::io::{AsyncBufReadExt, BufReader};

use tddy_task_api::api::{LoggedProcess, LoggedProcesses};
use tddy_task_contract::TaskBody;
use tddy_task_handle::task_log::{LogStream, TaskLog};
use tddy_task_handle::{TaskContext, TaskStatus};

/// Runs programs as operating-system child processes.
pub struct OsLoggedProcesses;

impl LoggedProcesses for OsLoggedProcesses {
    fn body_of(&self, process: LoggedProcess) -> Box<dyn TaskBody> {
        Box::new(OsProcessBody(process))
    }
}

/// The task body that runs one [`LoggedProcess`].
struct OsProcessBody(LoggedProcess);

#[async_trait]
impl TaskBody for OsProcessBody {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let program = &self.0.program;
        let mut child = match build_command(&self.0).spawn() {
            Ok(child) => child,
            Err(error) => {
                return TaskStatus::Failed {
                    message: format!("{}: {error}", program.display()),
                }
            }
        };
        let pid = child.id();
        if let Some(pid) = pid {
            ctx.register_child_pid(pid);
        }
        let stdout = child.stdout.take().expect("stdout was piped at spawn");
        let stderr = child.stderr.take().expect("stderr was piped at spawn");
        let log = ctx.log();
        let stdout_reader = tokio::spawn(stream_lines(stdout, log.clone(), LogStream::Stdout));
        let stderr_reader = tokio::spawn(stream_lines(stderr, log, LogStream::Stderr));
        let cancelled = ctx.cancel_token();

        tokio::select! {
            waited = child.wait() => {
                // The streams close as the child (and anything holding the pipes) exits; drain
                // them so no trailing line is lost.
                let _ = stdout_reader.await;
                let _ = stderr_reader.await;
                match waited {
                    Ok(exit) => {
                        if let Some(pid) = pid {
                            ctx.deregister_child_pid(pid);
                        }
                        TaskStatus::Completed {
                            exit_code: exit.code(),
                        }
                    }
                    Err(error) => TaskStatus::Failed {
                        message: format!("{}: {error}", program.display()),
                    },
                }
            }
            _ = cancelled.cancelled() => {
                // Kill the direct child and wait for it; the TERM→KILL escalation for anything it
                // left behind is the registry's safety net, not this body's. The kill fails only
                // when the child already exited, which the wait below collects either way.
                let _ = child.start_kill();
                let _ = child.wait().await;
                let _ = stdout_reader.await;
                let _ = stderr_reader.await;
                TaskStatus::Cancelled
            }
        }
    }
}

/// The command to spawn, with both pipes piped. The environment is exactly what the caller
/// asked for — `env_clear` plus the explicit `env` — never the daemon's inherited one.
fn build_command(process: &LoggedProcess) -> tokio::process::Command {
    let mut command = tokio::process::Command::new(&process.program);
    command.args(&process.args);
    if process.env_clear {
        command.env_clear();
    }
    for (name, value) in &process.env {
        command.env(name, value);
    }
    if let Some(cwd) = &process.cwd {
        command.current_dir(cwd);
    }
    command
        .stdout(std::process::Stdio::piped())
        .stderr(std::process::Stdio::piped());
    command
}

/// Append every line of `stream` to `log` as it arrives; a partial trailing line is appended when
/// the stream closes. Without a log the lines are still drained, so the pipes never back up.
async fn stream_lines(
    stream: impl tokio::io::AsyncRead + Unpin,
    log: Option<Arc<TaskLog>>,
    stream_kind: LogStream,
) {
    let mut reader = BufReader::new(stream);
    let mut raw = String::new();
    loop {
        raw.clear();
        match reader.read_line(&mut raw).await {
            Ok(0) => return,
            Ok(_) => {
                let text = raw.trim_end_matches(['\n', '\r']);
                if let Some(log) = &log {
                    log.append(stream_kind, text);
                }
            }
            Err(error) => {
                log::warn!(
                    target: "tddy_task::logged_process",
                    "reading the {stream_kind:?} stream stopped: {error}"
                );
                return;
            }
        }
    }
}
