//! This machine standing in for a remote-shell target: `/bin/sh -c <command>` as a local child.

use std::ffi::OsString;
use std::pin::Pin;
use std::process::Stdio;
use std::task::{Context, Poll};

use async_trait::async_trait;
use tddy_remote_shell_contract::{
    ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell, RemoteShellError,
    ShellAddress, StreamedExec, StreamedExit,
};
use tokio::io::{AsyncReadExt as _, AsyncWrite, AsyncWriteExt as _};
use tokio::process::{Child, ChildStderr, ChildStdin, ChildStdout, Command};

const SH: &str = "/bin/sh";

/// The shell of the machine a test runs on.
#[derive(Debug, Clone, Copy, Default)]
pub struct AShellOfThisMachine;

#[async_trait]
impl RemoteShell for AShellOfThisMachine {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("local", "this machine")
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        let mut child = spawn(&request.command)?;
        let (mut stdin, mut stdout, mut stderr) = pipes_of(&mut child)?;
        let work = async move {
            let feed = async {
                if let Some(bytes) = request.stdin {
                    // A command that does not read its input closes the pipe first.
                    let _ = stdin.write_all(&bytes).await;
                }
                drop(stdin);
            };
            let read_stdout = async {
                let mut bytes = Vec::new();
                stdout.read_to_end(&mut bytes).await.map(|_| bytes)
            };
            let read_stderr = async {
                let mut bytes = Vec::new();
                stderr.read_to_end(&mut bytes).await.map(|_| bytes)
            };
            let (status, (), stdout, stderr) =
                tokio::join!(child.wait(), feed, read_stdout, read_stderr);
            Ok::<_, std::io::Error>(ExecOutput {
                status: status?.code().unwrap_or(-1),
                stdout: stdout?,
                stderr: stderr?,
            })
        };
        tokio::time::timeout(request.deadline, work)
            .await
            .map_err(|_| RemoteShellError::TimedOut {
                address: self.address(),
                after: request.deadline,
                command: request.command.clone(),
            })?
            .map_err(spawn_error)
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        let mut child = spawn(command)?;
        let (stdin, stdout, stderr) = pipes_of(&mut child)?;
        Ok(StreamedExec {
            stdin: Box::new(ClosableStdin(Some(stdin))),
            stdout: Box::new(stdout),
            stderr: Box::new(stderr),
            exit: StreamedExit::new(async move {
                child
                    .wait()
                    .await
                    .map(|status| status.code().unwrap_or(-1))
                    .map_err(spawn_error)
            }),
        })
    }

    fn interactive(&self, command: &str) -> InteractiveCommand {
        InteractiveCommand {
            argv: vec![
                OsString::from(SH),
                OsString::from("-c"),
                OsString::from(command),
            ],
            env: Vec::new(),
            exit: InteractiveExit::ClientStatus,
        }
    }
}

fn spawn(command: &str) -> Result<Child, RemoteShellError> {
    Command::new(SH)
        .arg("-c")
        .arg(command)
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .kill_on_drop(true)
        .spawn()
        .map_err(spawn_error)
}

fn spawn_error(error: std::io::Error) -> RemoteShellError {
    RemoteShellError::Spawn(format!("{SH}: {error}"))
}

fn pipes_of(child: &mut Child) -> Result<(ChildStdin, ChildStdout, ChildStderr), RemoteShellError> {
    let missing = |pipe: &str| RemoteShellError::Spawn(format!("{SH} child has no {pipe}"));
    Ok((
        child.stdin.take().ok_or_else(|| missing("stdin"))?,
        child.stdout.take().ok_or_else(|| missing("stdout"))?,
        child.stderr.take().ok_or_else(|| missing("stderr"))?,
    ))
}

/// A streamed command's stdin: shutting it down drops the pipe, which is the command's EOF.
struct ClosableStdin(Option<ChildStdin>);

impl AsyncWrite for ClosableStdin {
    fn poll_write(
        mut self: Pin<&mut Self>,
        cx: &mut Context<'_>,
        buf: &[u8],
    ) -> Poll<std::io::Result<usize>> {
        match self.0.as_mut() {
            Some(stdin) => Pin::new(stdin).poll_write(cx, buf),
            None => Poll::Ready(Err(std::io::ErrorKind::BrokenPipe.into())),
        }
    }

    fn poll_flush(mut self: Pin<&mut Self>, cx: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        match self.0.as_mut() {
            Some(stdin) => Pin::new(stdin).poll_flush(cx),
            None => Poll::Ready(Ok(())),
        }
    }

    fn poll_shutdown(mut self: Pin<&mut Self>, _: &mut Context<'_>) -> Poll<std::io::Result<()>> {
        self.0 = None;
        Poll::Ready(Ok(()))
    }
}
