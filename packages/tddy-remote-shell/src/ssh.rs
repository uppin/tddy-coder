//! OpenSSH as a remote-shell transport: the `ssh` client on this host, so `~/.ssh/config` and
//! ssh-agent apply. `BatchMode=yes` always — an unloaded key is a hard failure, never a prompt.

use std::ffi::OsString;
use std::path::{Path, PathBuf};
use std::process::Stdio;

use std::sync::Arc;

use async_trait::async_trait;
use tokio::process::Command;

use crate::{
    AgentForwarding, ExecObserver, ExecOutput, ExecRequest, InteractiveCommand, InteractiveExit,
    RemoteShell, RemoteShellError, ShellAddress, SshShells, StreamedExec,
};

/// The [`SshShells`] of this host: the [`SshShell`] on the `ssh` on `PATH`.
pub struct OpenSshShells;

impl SshShells for OpenSshShells {
    fn ssh_shell(&self, alias: &str) -> Arc<dyn RemoteShell> {
        Arc::new(SshShell::new(alias))
    }
}

/// A shell on the ssh `Host` alias `alias`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SshShell {
    ssh: PathBuf,
    alias: String,
    forwarding: AgentForwarding,
}

impl SshShell {
    /// The tag of this transport in a [`ShellAddress`].
    pub const TRANSPORT: &'static str = "ssh";

    /// The shell on `alias`, reached through the `ssh` on `PATH`.
    pub fn new(alias: impl Into<String>) -> Self {
        Self::through("ssh", alias)
    }

    /// [`Self::new`], reaching the target through the ssh client `ssh_binary`.
    pub fn through(ssh_binary: impl Into<PathBuf>, alias: impl Into<String>) -> Self {
        Self {
            ssh: ssh_binary.into(),
            alias: alias.into(),
            forwarding: AgentForwarding::Off,
        }
    }

    /// This shell, forwarding the caller's ssh agent to the target or not (`#target-key` 1/3):
    /// `-o ForwardAgent=yes` or `-o ForwardAgent=no` on every connection it opens, so the
    /// caller's `~/.ssh/config` never decides it.
    pub fn forwarding_agent(mut self, forwarding: AgentForwarding) -> Self {
        self.forwarding = forwarding;
        self
    }

    /// The ssh client this shell runs.
    pub fn ssh_binary(&self) -> &Path {
        &self.ssh
    }

    /// The `Host` alias this shell reaches.
    pub fn alias(&self) -> &str {
        &self.alias
    }

    /// The connection options every ssh this crate starts carries, as `-o <option>` pairs: no
    /// prompt (`BatchMode=yes`), and a connection that cannot hang (`ConnectTimeout=15`,
    /// `ServerAliveInterval=5`, `ServerAliveCountMax=3`).
    pub fn ssh_options() -> Vec<String> {
        [
            "BatchMode=yes",
            "ConnectTimeout=15",
            "ServerAliveInterval=5",
            "ServerAliveCountMax=3",
        ]
        .into_iter()
        .flat_map(|option| ["-o".to_string(), option.to_string()])
        .collect()
    }

    /// This shell's forwarding choice as `-o ForwardAgent=yes|no`: an explicit answer on every
    /// connection it opens, so the caller's `~/.ssh/config` never decides it (`#target-key` 1/3).
    fn forward_agent_args(&self) -> [&'static str; 2] {
        match self.forwarding {
            AgentForwarding::On => ["-o", "ForwardAgent=yes"],
            AgentForwarding::Off => ["-o", "ForwardAgent=no"],
        }
    }

    fn command(&self, remote_command: &str) -> Command {
        let mut command = Command::new(&self.ssh);
        command
            .args(Self::ssh_options())
            .args(self.forward_agent_args())
            .arg("--")
            .arg(&self.alias)
            .arg(remote_command)
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::piped())
            .kill_on_drop(true);
        command
    }
}

#[async_trait]
impl RemoteShell for SshShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new(Self::TRANSPORT, self.alias.clone())
    }

    fn agent_forwarding(&self) -> AgentForwarding {
        self.forwarding
    }

    /// `ssh <options> -- <alias> <command>`. OpenSSH's own exit status 255 is
    /// [`RemoteShellError::Unreachable`] with what it wrote to stderr.
    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.exec_observed(request, &crate::NoObserver).await
    }

    /// [`Self::exec`], telling `observer` each whole stderr line as the command writes it.
    async fn exec_observed(
        &self,
        request: ExecRequest,
        observer: &dyn ExecObserver,
    ) -> Result<ExecOutput, RemoteShellError> {
        let output = crate::child::run_to_end(
            self.command(&request.command),
            &self.ssh,
            request.stdin,
            request.deadline,
            self.address(),
            &request.command,
            observer,
        )
        .await?;
        if output.code == 255 {
            return Err(RemoteShellError::Unreachable {
                kind: crate::UnreachableKind::Transport,
                address: self.address(),
                detail: String::from_utf8_lossy(&output.stderr).trim().to_string(),
            });
        }
        Ok(ExecOutput {
            status: output.code,
            stdout: output.stdout,
            stderr: output.stderr,
        })
    }

    async fn exec_streamed(&self, command: &str) -> Result<StreamedExec, RemoteShellError> {
        crate::child::stream(self.command(command), &self.ssh)
    }

    /// `ssh -tt <options> -- <alias> <command>`.
    fn interactive(&self, command: &str) -> InteractiveCommand {
        let mut argv: Vec<OsString> = vec![self.ssh.as_os_str().to_os_string(), "-tt".into()];
        argv.extend(Self::ssh_options().into_iter().map(OsString::from));
        argv.extend(self.forward_agent_args().map(OsString::from));
        argv.push("--".into());
        argv.push(self.alias.clone().into());
        argv.push(command.into());
        InteractiveCommand {
            argv,
            env: Vec::new(),
            exit: InteractiveExit::ClientStatus,
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn the_connection_options_never_prompt_and_cannot_hang() {
        // Given / When
        let options = SshShell::ssh_options();

        // Then
        assert_eq!(
            options,
            [
                "-o",
                "BatchMode=yes",
                "-o",
                "ConnectTimeout=15",
                "-o",
                "ServerAliveInterval=5",
                "-o",
                "ServerAliveCountMax=3",
            ]
        );
    }

    /// The words of `argv` after the program, as strings.
    fn words_of(interactive: &InteractiveCommand) -> Vec<String> {
        interactive
            .argv
            .iter()
            .skip(1)
            .map(|word| word.to_string_lossy().into_owned())
            .collect()
    }

    /// Whether `words` holds `-o <option>` as one adjacent pair.
    fn has_option(words: &[String], option: &str) -> bool {
        words
            .windows(2)
            .any(|pair| pair[0] == "-o" && pair[1] == option)
    }

    #[test]
    fn an_interactive_ssh_does_not_forward_the_agent_by_default() {
        // Given a shell on an alias, with no forwarding choice made
        let shell = SshShell::through("/opt/bin/ssh", "buildbox");

        // When the agent's terminal command is asked for
        let words = words_of(&shell.interactive("exec claude"));

        // Then it refuses forwarding outright, so the operator's `~/.ssh/config` cannot turn it on
        assert!(has_option(&words, "ForwardAgent=no"), "{words:?}");
        assert!(!has_option(&words, "ForwardAgent=yes"), "{words:?}");
        assert_eq!(shell.agent_forwarding(), AgentForwarding::Off);
    }

    #[test]
    fn an_interactive_ssh_forwards_the_agent_when_opted_in() {
        // Given a shell whose session asked for the operator's agent
        let shell =
            SshShell::through("/opt/bin/ssh", "buildbox").forwarding_agent(AgentForwarding::On);

        // When the agent's terminal command is asked for
        let words = words_of(&shell.interactive("exec claude"));

        // Then the connection forwards it
        assert!(has_option(&words, "ForwardAgent=yes"), "{words:?}");
        assert!(!has_option(&words, "ForwardAgent=no"), "{words:?}");
        assert_eq!(shell.agent_forwarding(), AgentForwarding::On);
    }

    /// A stand-in `ssh` that prints each argument it was given on a line of its own.
    fn an_ssh_that_prints_its_arguments() -> (tempfile::TempDir, PathBuf) {
        use std::os::unix::fs::PermissionsExt as _;
        let dir = tempfile::tempdir().expect("a directory for the stand-in ssh");
        let path = dir.path().join("ssh");
        std::fs::write(&path, "#!/bin/sh\nprintf '%s\\n' \"$@\"\n")
            .expect("the stand-in ssh is written");
        std::fs::set_permissions(&path, std::fs::Permissions::from_mode(0o755))
            .expect("the stand-in ssh is executable");
        (dir, path)
    }

    #[tokio::test]
    async fn a_one_shot_ssh_carries_the_forwarding_choice() {
        // Given one shell that forwards and one that does not, through an ssh that echoes its argv
        let (_dir, ssh) = an_ssh_that_prints_its_arguments();
        let forwarding = SshShell::through(&ssh, "buildbox").forwarding_agent(AgentForwarding::On);
        let not_forwarding = SshShell::through(&ssh, "buildbox");

        // When each runs a one-shot command
        let forwarded = forwarding
            .exec(ExecRequest::new("git fetch"))
            .await
            .expect("the stand-in ssh runs");
        let not_forwarded = not_forwarding
            .exec(ExecRequest::new("git fetch"))
            .await
            .expect("the stand-in ssh runs");

        // Then each connection carries its own choice — a clone on the target uses the same agent
        // as the session's terminal
        let lines = |output: &ExecOutput| -> Vec<String> {
            String::from_utf8_lossy(&output.stdout)
                .lines()
                .map(str::to_string)
                .collect()
        };
        assert!(has_option(&lines(&forwarded), "ForwardAgent=yes"));
        assert!(has_option(&lines(&not_forwarded), "ForwardAgent=no"));
    }

    #[test]
    fn an_ssh_shell_is_addressed_by_its_alias() {
        // Given
        let shell = SshShell::through("/opt/bin/ssh", "buildbox");

        // When
        let address = shell.address();

        // Then
        assert_eq!(address, ShellAddress::new("ssh", "buildbox"));
        assert_eq!(shell.ssh_binary(), Path::new("/opt/bin/ssh"));
        assert_eq!(shell.alias(), "buildbox");
    }
}
