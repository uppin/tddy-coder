use crate::coder::one_shot::next_pgid_file;
use crate::coder::one_shot::one_shot_command;
use crate::coder::one_shot::read_noting_the_marker;
use crate::coder::one_shot::stdin_lines;
use crate::coder::one_shot::OneShotTimings;
use crate::coder::remote_group::RemoteGroupGuard;
use crate::coder::CoderShell;
use crate::coder::CoderStdin;
use crate::{
    AgentForwarding, ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit, RemoteShell,
    RemoteShellError, ShellAddress, StreamedExec,
};
use async_trait::async_trait;
use std::ffi::OsString;

#[async_trait]
impl RemoteShell for CoderShell {
    /// The transport's tag and the workspace as `coder ssh` names it.
    fn address(&self) -> ShellAddress {
        ShellAddress::new(Self::TRANSPORT, self.workspace.to_string())
    }

    fn agent_forwarding(&self) -> AgentForwarding {
        self.forwarding
    }

    /// `coder ssh --disable-autostart <workspace> -- sh -c '<command>'`, with
    /// [`Self::URL_VARIABLE`] and [`Self::SESSION_TOKEN_VARIABLE`] set on that child alone. A
    /// `coder` that exits non-zero without having run the command — a workspace that is stopped,
    /// an agent that is not connected, a token the deployment refuses — is
    /// [`RemoteShellError::Unreachable`] with what it wrote to stderr.
    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.exec_observed(request, &crate::NoObserver).await
    }

    /// [`Self::exec`], telling `observer` each line the command wrote while it runs. `coder ssh`
    /// runs the command in a pty, which merges the command's stderr into its stdout — so the
    /// lines told are the merged stream's, the command's stdout lines among them. That is
    /// intended for a pty transport: a caller that needs the two apart streams a streamed
    /// command ([`Self::exec_streamed`]) has.
    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn crate::ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        use tokio::io::AsyncWriteExt as _;

        let deadline = request.deadline;
        let lines = request.stdin.as_deref().map(stdin_lines);
        let pgid_file = next_pgid_file();
        let wrapped = one_shot_command(
            &request.command,
            lines
                .as_ref()
                .zip(request.stdin.as_ref())
                .map(|(lines, bytes)| (lines.len(), bytes.len())),
            deadline,
            &pgid_file,
        );
        let mut child = self
            .command(&wrapped)
            .spawn()
            .map_err(|error| self.spawn_error(error))?;
        let (mut stdin, mut stdout, mut stderr) = Self::take_pipes(&mut child)?;
        let coder_path = self.coder.clone();
        let timings = OneShotTimings::started(child.id());
        let mut guard = RemoteGroupGuard::new(self.clone(), pgid_file);
        let work = async {
            let marker_arrived = tokio::sync::Notify::new();
            let outputs = timings.await_all(
                child.wait(),
                read_noting_the_marker(&mut stdout, &marker_arrived, observer),
                read_noting_the_marker(&mut stderr, &marker_arrived, observer),
            );
            // The lines go only to a command that has turned its pty's echo off, which it has
            // once its marker has arrived; a call that ends without one never sends them.
            let feed = async {
                if let Some(lines) = lines {
                    marker_arrived.notified().await;
                    let _ = stdin.write_all(&lines).await;
                    let _ = stdin.flush().await;
                }
                drop(stdin);
            };
            tokio::pin!(outputs);
            tokio::select! {
                finished = &mut outputs => finished,
                () = feed => outputs.await,
            }
        };
        let finished = tokio::time::timeout(deadline, work).await;
        let command = crate::redact::command_head(&request.command);
        timings.log(&command, finished.is_ok());
        let Ok((status, stdout, stderr)) = finished else {
            let (address, after) = (self.address(), deadline);
            return Err(RemoteShellError::TimedOut {
                address,
                after,
                command,
            });
        };
        // The command ended on its own: its process group is gone and the wrapper has removed
        // the pgid file. A timed-out call stays armed — its guard stops what the watchdog may
        // be late to.
        guard.armed = false;
        let status = status.map_err(|error| {
            RemoteShellError::Spawn(format!("{}: {error}", coder_path.display()))
        })?;
        self.output_of(status.code().unwrap_or(-1), stdout, stderr)
    }

    /// The command over OpenSSH, through `coder ssh --stdio` as its `ProxyCommand`: plain pipes,
    /// so the bytes are the command's own, its stderr is separate and its stdin's end is an EOF.
    /// `coder ssh` without `--stdio` runs a pty, which merges stderr, never ends the input and
    /// rewrites line endings.
    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        let mut child = self
            .ssh_command(command)
            .spawn()
            .map_err(|error| RemoteShellError::Spawn(format!("{}: {error}", self.ssh.display())))?;
        let (stdin, stdout, stderr) = Self::take_pipes(&mut child)?;
        let ssh_path = self.ssh.clone();
        Ok(StreamedExec {
            stdin: Box::new(CoderStdin { inner: Some(stdin) }),
            stdout: Box::new(stdout),
            stderr: Box::new(stderr),
            exit: crate::StreamedExit::new(async move {
                child
                    .wait()
                    .await
                    .map(|status| status.code().unwrap_or(-1))
                    .map_err(|error| {
                        RemoteShellError::Spawn(format!("{}: {error}", ssh_path.display()))
                    })
            }),
        })
    }

    /// `coder ssh --disable-autostart [--forward-agent] <workspace> -- <command>` (no `-t`:
    /// v2.33.5 refuses it, and the CLI gives the command the caller's PTY), the two variables in
    /// the command's `env`. `--forward-agent` — only when the session asked for the operator's
    /// agent (`#target-key` 1/3) — exposes the caller's ssh agent (the transport client
    /// is given the daemon's `SSH_AUTH_SOCK`, see tddy-agent-launch remote_agent_launch.rs
    /// transport_client) as `SSH_AUTH_SOCK` on the workspace so the agent's git over SSH
    /// authenticates with the operator's keys; a `tmux new-session` made by this command takes the
    /// variable from it via tmux's update-environment, while panes of a session that already lives
    /// keep theirs.
    fn interactive(&self, command: &str) -> InteractiveCommand {
        let mut argv: Vec<OsString> = vec![
            self.coder.as_os_str().to_os_string(),
            "ssh".into(),
            "--disable-autostart".into(),
        ];
        if self.forwarding == AgentForwarding::On {
            argv.push("--forward-agent".into());
        }
        argv.extend([
            self.workspace.to_string().into(),
            "--".into(),
            command.into(),
        ]);
        InteractiveCommand {
            argv,
            env: self.credential_env(),
            exit: InteractiveExit::ReportedLast {
                client_code: Self::FAILED_COMMAND_EXIT_CODE,
                marker: Self::FAILED_COMMAND_STATUS,
            },
        }
    }
}
