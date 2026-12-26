//! Local vs remote execution backends for the exec catalog.
//!
//! The coding agent never opens SSH from its jail. Dispatch stays IPC/HTTP/LiveKit to the
//! code-managing daemon; that daemon picks [`LocalShell`] (empty `ssh_config_host`) or
//! [`RemoteShell`] (`ssh -o BatchMode=yes <alias>`). A BatchMode failure is the result — never a
//! fallback to the host filesystem.

mod remote_tools;

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_core::{contain_remote_path, shell_single_quote};
use tddy_remote_shell::ExecRequest;

use crate::contained_shell::run_contained;
use crate::{contain_path, execute_tool_with_env, ToolOutcome};
use tddy_task::TaskRegistry;

/// Why a shell operation could not complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ShellError {
    /// Behaviour that is published but not yet wired (`TODO(exec)`).
    Unimplemented(String),
    /// The host filesystem or the OpenSSH child failed.
    Io(String),
}

impl std::fmt::Display for ShellError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unimplemented(m) | Self::Io(m) => write!(f, "{m}"),
        }
    }
}

impl std::error::Error for ShellError {}

/// Which backend a session is executing through.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ShellKind {
    Local,
    Remote,
}

/// File and command operations contained against a worktree root — local disk or an SSH target.
#[async_trait]
pub trait Shell: Send + Sync {
    fn kind(&self) -> ShellKind;
    /// Worktree root tools are contained against (a local path, or an absolute path on the target).
    fn root(&self) -> &str;
    async fn read_to_string(&self, path: &str) -> Result<String, ShellError>;
    async fn write_string(&self, path: &str, contents: &str) -> Result<(), ShellError>;
    async fn run(&self, command: &str) -> Result<std::process::Output, ShellError>;
}

/// Today's exec path: the code-managing host's own filesystem.
pub struct LocalShell {
    root: PathBuf,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
}

impl LocalShell {
    /// A local shell rooted at `root`, its reads and writes running through `fs`.
    pub fn with_fs(root: impl Into<PathBuf>, fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self {
            root: root.into(),
            fs,
        }
    }
}

#[async_trait]
impl Shell for LocalShell {
    fn kind(&self) -> ShellKind {
        ShellKind::Local
    }

    fn root(&self) -> &str {
        self.root.to_str().unwrap_or("")
    }

    async fn read_to_string(&self, path: &str) -> Result<String, ShellError> {
        let resolved = contain_path(&self.root, path).map_err(ShellError::Io)?;
        self.fs
            .read_to_string(&resolved)
            .map_err(|e| ShellError::Io(e.to_string()))
    }

    async fn write_string(&self, path: &str, contents: &str) -> Result<(), ShellError> {
        let resolved = contain_path(&self.root, path).map_err(ShellError::Io)?;
        if let Some(parent) = resolved.parent() {
            self.fs
                .create_dir_all(parent)
                .map_err(|e| ShellError::Io(e.to_string()))?;
        }
        self.fs
            .write(&resolved, contents.as_bytes())
            .map_err(|e| ShellError::Io(e.to_string()))
    }

    async fn run(&self, command: &str) -> Result<std::process::Output, ShellError> {
        // No budget: this surface has never carried one, and the caller owns the deadline.
        run_contained(command, &self.root, &[], None)
            .await
            .map_err(|e| ShellError::Io(e.to_string()))
    }
}

/// Exec catalog on an SSH target that has no tddy-daemon. OpenSSH CLI so `~/.ssh/config` and
/// ssh-agent apply; `BatchMode=yes` so an unloaded key is a hard failure.
pub struct RemoteShell {
    host_alias: String,
    remote_root: String,
    /// The port every command of this shell runs through.
    port: Arc<dyn tddy_remote_shell::RemoteShell>,
}

impl RemoteShell {
    pub fn new(host_alias: impl Into<String>, remote_root: impl Into<String>) -> Self {
        let host_alias = host_alias.into();
        Self {
            port: Arc::new(tddy_remote_shell::SshShell::new(host_alias.clone())),
            host_alias,
            remote_root: remote_root.into(),
        }
    }

    /// The exec catalog on the target `port` reaches, contained against `remote_root` there. Every
    /// read, write and command runs through the port; a failure of the port is the tool's result.
    pub fn over(
        port: Arc<dyn tddy_remote_shell::RemoteShell>,
        remote_root: impl Into<String>,
    ) -> Self {
        Self {
            host_alias: port.address().name,
            remote_root: remote_root.into(),
            port,
        }
    }

    pub fn host_alias(&self) -> &str {
        &self.host_alias
    }

    fn contain(&self, path: &str) -> Result<String, ShellError> {
        contain_remote_path(self.root(), path).map_err(ShellError::Io)
    }

    async fn ssh_run(
        &self,
        remote_shell_command: &str,
    ) -> Result<std::process::Output, ShellError> {
        let output = self
            .port
            .exec(ExecRequest::new(remote_shell_command))
            .await
            .map_err(|error| ShellError::Io(error.to_string()))?;
        Ok(exec_output_to_process_output(output))
    }
}

/// Convert a port output to a `std::process::Output` for the `Shell` trait's existing callers.
fn exec_output_to_process_output(output: tddy_remote_shell::ExecOutput) -> std::process::Output {
    #[cfg(unix)]
    let status = {
        use std::os::unix::process::ExitStatusExt as _;
        // Reconstruct an exited status from the port's exit code. A negative status (e.g.
        // signal-killed or unknown) must stay non-zero rather than saturating to 0 (success).
        let raw = if output.status < 0 {
            1 << 8
        } else {
            (output.status & 0xff) << 8
        };
        std::process::ExitStatus::from_raw(raw)
    };
    #[cfg(not(unix))]
    let status = {
        let _ = output.status;
        // Non-Unix targets have no public exited-status constructor; callers only read
        // stdout/stderr there, so a success status stands in for the port's code.
        std::process::Command::new("true")
            .status()
            .expect("a success status")
    };
    std::process::Output {
        status,
        stdout: output.stdout,
        stderr: output.stderr,
    }
}

/// Format a non-zero exit from a remote shell helper command as a [`ShellError::Io`].
fn nonzero_shell_error(op: &str, out: &std::process::Output) -> ShellError {
    let stderr = String::from_utf8_lossy(&out.stderr).trim().to_string();
    if stderr.is_empty() {
        ShellError::Io(format!(
            "{op} failed with status {}",
            out.status.code().unwrap_or(-1)
        ))
    } else {
        ShellError::Io(stderr)
    }
}

#[async_trait]
impl Shell for RemoteShell {
    fn kind(&self) -> ShellKind {
        ShellKind::Remote
    }

    fn root(&self) -> &str {
        &self.remote_root
    }

    async fn read_to_string(&self, path: &str) -> Result<String, ShellError> {
        let abs = self.contain(path)?;
        let remote_cmd = format!("cat {}", shell_single_quote(&abs));
        let out = self.ssh_run(&remote_cmd).await?;
        if !out.status.success() {
            return Err(nonzero_shell_error("cat", &out));
        }
        Ok(String::from_utf8_lossy(&out.stdout).into_owned())
    }

    async fn write_string(&self, path: &str, contents: &str) -> Result<(), ShellError> {
        let abs = self.contain(path)?;
        let parent = abs.rsplit_once('/').map(|(p, _)| p).unwrap_or(".");
        let encoded = base64_encode(contents);
        let remote_cmd = format!(
            "set -e; mkdir -p {}; printf %s {} | base64 -d > {}",
            shell_single_quote(parent),
            shell_single_quote(&encoded),
            shell_single_quote(&abs),
        );
        let out = self.ssh_run(&remote_cmd).await?;
        if !out.status.success() {
            return Err(nonzero_shell_error("write", &out));
        }
        Ok(())
    }

    async fn run(&self, command: &str) -> Result<std::process::Output, ShellError> {
        let root = shell_single_quote(self.root());
        let remote_cmd = format!("cd {} && {}", root, command);
        self.ssh_run(&remote_cmd).await
    }
}

fn base64_encode(bytes: &str) -> String {
    use base64::{engine::general_purpose::STANDARD, Engine as _};
    STANDARD.encode(bytes.as_bytes())
}

/// Pick the backend a session's exec catalog uses. Empty alias is LocalShell; a set alias is
/// RemoteShell and never falls back.
pub fn session_shell(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    local_root: PathBuf,
    ssh_config_host: &str,
) -> Box<dyn Shell> {
    if ssh_config_host.is_empty() {
        Box::new(LocalShell::with_fs(local_root, fs))
    } else {
        Box::new(RemoteShell::new(
            ssh_config_host,
            local_root.to_string_lossy().into_owned(),
        ))
    }
}

/// Dispatch one exec-catalog tool through `shell`. LocalShell is today's [`execute_tool`].
pub async fn execute_tool_on_shell(
    fs: &dyn tddy_fs_contract::Fs,
    shell: &dyn Shell,
    tool_name: &str,
    args_json: &str,
    registry: &TaskRegistry,
    session_id: &str,
) -> ToolOutcome {
    match shell.kind() {
        ShellKind::Local => {
            execute_tool_with_env(
                fs,
                Path::new(shell.root()),
                tool_name,
                args_json,
                registry,
                session_id,
                &[],
            )
            .await
        }
        ShellKind::Remote => {
            remote_tools::execute_tool_on_remote_shell(
                shell, tool_name, args_json, registry, session_id,
            )
            .await
        }
    }
}
