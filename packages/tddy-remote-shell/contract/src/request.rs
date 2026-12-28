//! One command to run to completion on the target, and what it left behind.

use std::time::Duration;

use crate::{RemoteShellError, DEFAULT_EXEC_DEADLINE};

/// One command to run to completion on the target.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecRequest {
    /// A POSIX shell command line, run by the target's shell.
    pub command: String,
    /// What the command reads on its standard input; `None` gives it an empty one.
    pub stdin: Option<Vec<u8>>,
    /// The wall-clock bound on the whole call, connecting included. Past it the command is stopped
    /// and the call fails [`RemoteShellError::TimedOut`].
    pub deadline: Duration,
}

impl ExecRequest {
    /// `command` with no stdin, bounded by [`DEFAULT_EXEC_DEADLINE`].
    pub fn new(command: impl Into<String>) -> Self {
        Self {
            command: command.into(),
            stdin: None,
            deadline: DEFAULT_EXEC_DEADLINE,
        }
    }

    /// This request with `stdin` on the command's standard input.
    pub fn with_stdin(mut self, stdin: impl Into<Vec<u8>>) -> Self {
        self.stdin = Some(stdin.into());
        self
    }

    /// This request bounded by `deadline`.
    pub fn within(mut self, deadline: Duration) -> Self {
        self.deadline = deadline;
        self
    }
}

/// What a command that ran to completion left behind. A non-zero `status` is still an output:
/// [`RemoteShell::exec`](crate::RemoteShell::exec) returns it as `Ok`, and a caller that needs
/// success asks [`ExecOutput::success_or_exited`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ExecOutput {
    pub status: i32,
    pub stdout: Vec<u8>,
    pub stderr: Vec<u8>,
}

impl ExecOutput {
    /// A command that exited zero having printed `stdout`.
    pub fn succeeded(stdout: impl Into<Vec<u8>>) -> Self {
        Self {
            status: 0,
            stdout: stdout.into(),
            stderr: Vec::new(),
        }
    }

    /// A command that exited `status` having written `stderr`.
    pub fn exited(status: i32, stderr: impl Into<Vec<u8>>) -> Self {
        Self {
            status,
            stdout: Vec::new(),
            stderr: stderr.into(),
        }
    }

    /// This output when the command exited zero; otherwise [`RemoteShellError::Exited`] carrying
    /// the status and what the command wrote to stderr.
    pub fn success_or_exited(self) -> Result<Self, RemoteShellError> {
        if self.status == 0 {
            Ok(self)
        } else {
            Err(RemoteShellError::Exited {
                status: self.status,
                stderr: String::from_utf8_lossy(&self.stderr).into_owned(),
            })
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn a_request_runs_without_stdin_within_the_default_deadline_unless_told_otherwise() {
        // Given / When
        let plain = ExecRequest::new("true");
        let fed = ExecRequest::new("cat")
            .with_stdin("in")
            .within(Duration::from_secs(1));

        // Then
        assert_eq!((plain.stdin, plain.deadline), (None, DEFAULT_EXEC_DEADLINE));
        assert_eq!(
            (fed.stdin, fed.deadline),
            (Some(b"in".to_vec()), Duration::from_secs(1))
        );
    }

    #[test]
    fn an_output_that_exited_zero_is_a_success() {
        // Given
        let output = ExecOutput::succeeded("done\n");

        // When
        let checked = output.clone().success_or_exited();

        // Then
        assert_eq!(checked, Ok(output));
    }

    #[test]
    fn an_output_that_exited_non_zero_is_an_exited_error_carrying_its_stderr() {
        // Given
        let output = ExecOutput::exited(3, "fatal: not a git repository\n");

        // When
        let checked = output.success_or_exited();

        // Then
        assert_eq!(
            checked,
            Err(RemoteShellError::Exited {
                status: 3,
                stderr: "fatal: not a git repository\n".to_string(),
            })
        );
    }
}
