//! As-user tmux pane environment file contract (`#supervised-rpi5 5/5`):
//! writes a `0600` pane env file through `RemoteShell` stdin without calling `libc::chown` and
//! without leaking any secret environment value onto shell argv.

use std::sync::Mutex;

use async_trait::async_trait;
use tddy_cli_sessions::tmux::pane_env::write_pane_env_file_via_shell;
use tddy_remote_shell_api::api::{
    ExecOutput, ExecRequest, RemoteShell, RemoteShellError, ShellAddress, StreamedExec,
};

struct RecordingShell {
    commands: Mutex<Vec<ExecRequest>>,
    stdout_path: String,
}

#[async_trait]
impl RemoteShell for RecordingShell {
    fn address(&self) -> ShellAddress {
        ShellAddress::new("stub", "mantas")
    }

    async fn exec(&self, request: ExecRequest) -> Result<ExecOutput, RemoteShellError> {
        self.commands.lock().unwrap().push(request);
        Ok(ExecOutput {
            status: 0,
            stdout: format!("{}\n", self.stdout_path).into_bytes(),
            stderr: Vec::new(),
        })
    }

    async fn exec_streamed(&self, _command: &str) -> Result<StreamedExec, RemoteShellError> {
        Err(RemoteShellError::Spawn("unused".to_string()))
    }

    fn interactive(&self, command: &str) -> tddy_remote_shell_api::api::InteractiveCommand {
        tddy_remote_shell_api::api::InteractiveCommand {
            argv: vec![
                std::ffi::OsString::from("/bin/sh"),
                std::ffi::OsString::from("-c"),
                std::ffi::OsString::from(command),
            ],
            env: Vec::new(),
            exit: tddy_remote_shell_api::api::InteractiveExit::ClientStatus,
        }
    }
}

#[tokio::test]
async fn write_pane_env_file_via_shell_sends_secrets_only_on_stdin_and_returns_user_owned_path() {
    // Given a recording OS-user shell and an env map carrying an API token secret
    let secret = "sk-ant-top-secret-pane-token";
    let shell = RecordingShell {
        commands: Mutex::new(Vec::new()),
        stdout_path: "/run/user/1000/tddy-pane-env/sess-1.env".to_string(),
    };
    let env = vec![("ANTHROPIC_API_KEY".to_string(), secret.to_string())];

    // When writing the pane env file through the shell
    let path = write_pane_env_file_via_shell(&shell, "sess-1", &env)
        .await
        .expect("shell-backed pane env write succeeds");

    // Then the returned path matches, the secret never appeared in shell argv, and stdin carried it
    assert_eq!(
        path.to_string_lossy(),
        "/run/user/1000/tddy-pane-env/sess-1.env"
    );
    let recorded = shell.commands.lock().unwrap();
    assert_eq!(recorded.len(), 1);
    assert!(
        !recorded[0].command.contains(secret),
        "secret value must never appear in command argv: {}",
        recorded[0].command
    );
    let stdin = recorded[0]
        .stdin
        .as_ref()
        .expect("env exports must travel over stdin");
    assert!(
        String::from_utf8_lossy(stdin).contains(secret),
        "expected stdin to contain exported secret"
    );
}
