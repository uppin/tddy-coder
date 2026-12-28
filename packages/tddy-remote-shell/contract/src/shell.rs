//! A shell on a machine the daemon does not serve.

use async_trait::async_trait;

use crate::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, FileMode, InteractiveCall,
    InteractiveCommand, RemoteShellError, ShellAddress, StreamedExec,
};

/// A shell on a machine the daemon does not serve.
#[async_trait]
pub trait RemoteShell: Send + Sync {
    /// Which target this shell reaches.
    fn address(&self) -> ShellAddress;

    /// Whether this shell's connection forwards the caller's ssh agent to the target
    /// (`#target-key` 1/3). Off unless a transport was built to forward it; a decorator reports
    /// its inner shell's.
    fn agent_forwarding(&self) -> AgentForwarding {
        AgentForwarding::Off
    }

    /// Run `request.command` to completion. A command that ran is `Ok` whatever its exit status;
    /// `Err` says the target was not reached, the deadline passed, or nothing could be started.
    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError>;

    /// [`Self::exec`], telling `observer` each stderr line as the command writes it. The output and
    /// the result are exactly [`Self::exec`]'s.
    ///
    /// The default tells `observer` nothing: a transport that can see its command's stderr while it
    /// runs overrides it.
    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        let _ = observer;
        self.exec(request).await
    }

    /// Start `command` with its three pipes open. Dropping the [`StreamedExec`] stops it.
    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError>;

    /// The local command line a PTY runs to be `command`'s terminal on the target.
    fn interactive(&self, command: &str) -> InteractiveCommand;

    /// [`Self::interactive`], and the recorded call it is when this shell records its calls
    /// (a recording shell, or a shell wrapping one): told as started now, and settled by the
    /// caller with how the command started (`#start-tab` 2/8). A shell that records nothing hands
    /// back no call.
    fn interactive_call(
        &self,
        command: &str,
    ) -> (InteractiveCommand, Option<InteractiveCall>) {
        (self.interactive(command), None)
    }

    /// The bytes of the file at `path` on the target. A file that cannot be read is
    /// [`RemoteShellError::Exited`] with what the target said.
    async fn read_file(&self, path: &str) -> Result<Vec<u8>, RemoteShellError> {
        let command = format!("cat {}", shell_single_quote(path));
        Ok(self
            .exec(ExecRequest::new(command))
            .await?
            .success_or_exited()?
            .stdout)
    }

    /// Write `bytes` to `path` on the target, creating its directory, with the permissions `mode`
    /// names. The bytes travel on the command's stdin, never on its command line.
    async fn write_file(
        &self,
        path: &str,
        bytes: &[u8],
        mode: FileMode,
    ) -> Result<(), RemoteShellError> {
        let dir = match path.rfind('/') {
            Some(0) => "/",
            Some(index) => &path[..index],
            None => ".",
        };
        let quoted_dir = shell_single_quote(dir);
        let quoted_path = shell_single_quote(path);
        let command = match mode {
            FileMode::OwnerOnly => {
                format!("umask 077; mkdir -p {quoted_dir} && cat > {quoted_path}")
            }
            FileMode::TargetDefault => {
                format!("mkdir -p {quoted_dir} && cat > {quoted_path}")
            }
        };
        self.exec(ExecRequest::new(command).with_stdin(bytes.to_vec()))
            .await?
            .success_or_exited()?;
        Ok(())
    }
}

/// Escape a string for a single-quoted POSIX shell argument.
pub fn shell_single_quote(value: &str) -> String {
    format!("'{}'", value.replace('\'', "'\"'\"'"))
}
