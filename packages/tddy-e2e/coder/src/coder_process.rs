//! The `tddy-coder` program, started with the stub agent in a git repository of its own.

use std::fs::File;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::Request;

use tddy_e2e_wire::remote::tddy_remote_client::TddyRemoteClient;

use crate::remote_stream::{RemoteStream, CHANNEL_CAPACITY};
use crate::stdio;

/// How long a start or a connect may take before it fails.
const WAIT: Duration = Duration::from_secs(10);
const ANNOUNCEMENT: &str = "gRPC server listening on ";
/// The variable Bazel sets to the program under test.
const PROGRAM_ENV: &str = "CARGO_BIN_EXE_tddy-coder";
/// The git program the workflow runs: a stub, never the host's git.
const GIT_ENV: &str = "TDDY_GIT_BIN";

/// A `tddy-coder` that runs the stub agent, serves stdio and gRPC, and waits for its feature input.
pub fn a_coder() -> CoderLaunch {
    CoderLaunch::default()
}

/// How a `tddy-coder` is to be started.
#[derive(Debug, Default)]
pub struct CoderLaunch {
    recipe: Option<String>,
    prompt: Option<String>,
    stdio_only: bool,
}

impl CoderLaunch {
    /// The workflow recipe; without one the program picks its own default.
    pub fn recipe(mut self, name: &str) -> Self {
        self.recipe = Some(name.to_string());
        self
    }

    /// The feature input, given on the command line: the workflow starts at once.
    pub fn prompt(mut self, text: &str) -> Self {
        self.prompt = Some(text.to_string());
        self
    }

    /// No gRPC listener.
    pub fn stdio_only(mut self) -> Self {
        self.stdio_only = true;
        self
    }

    /// Starts the program and returns once every transport asked for is ready.
    ///
    /// The kernel picks the gRPC port (`--grpc 0`) and the program announces it in its log, so nothing is probed and no
    /// other process can take it.
    pub async fn start(self) -> CoderProcess {
        let program = absolute_from_env(PROGRAM_ENV);
        let git = absolute_from_env(GIT_ENV);
        let dir = tempfile::Builder::new()
            .prefix("tddy-e2e-coder-")
            .tempdir()
            .expect("a temporary directory");
        let repo = dir.path().join("repo");
        let data = dir.path().join("data");
        let session = dir.path().join("session");
        let stderr_path = dir.path().join("stderr.log");
        create_repository(&git, &repo);
        std::fs::create_dir_all(&data).expect("create the data directory");
        let stderr = File::create(&stderr_path).expect("create the stderr file");

        let mut child = Command::new(&program)
            .current_dir(&repo)
            .env_clear()
            .env("HOME", dir.path())
            .env(GIT_ENV, &git)
            .args(self.arguments(&data, &session))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(stderr))
            .kill_on_drop(true)
            .spawn()
            .unwrap_or_else(|error| panic!("start {}: {error}", program.display()));
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let grpc_port = if self.stdio_only {
            None
        } else {
            let log = session.join("logs").join("debug.log");
            Some(announced_grpc_port(&mut child, &log, &stderr_path).await)
        };

        CoderProcess {
            _child: child,
            stdin,
            stdout,
            grpc_port,
            _dir: dir,
        }
    }

    fn arguments(&self, data: &Path, session: &Path) -> Vec<String> {
        let mut args = vec!["--agent", "stub", "--stdio"]
            .into_iter()
            .map(String::from)
            .collect::<Vec<_>>();
        if !self.stdio_only {
            args.extend(["--grpc", "0"].map(String::from));
        }
        args.extend(["--tddy-data-dir".to_string(), path_text(data)]);
        args.extend(["--session-dir".to_string(), path_text(session)]);
        if let Some(recipe) = &self.recipe {
            args.extend(["--recipe".to_string(), recipe.clone()]);
        }
        if let Some(prompt) = &self.prompt {
            args.extend(["--prompt".to_string(), prompt.clone()]);
        }
        args
    }
}

/// A running `tddy-coder`. Dropping it stops the program and deletes its repository, data and session.
///
/// The fields `_child` and `_dir` are held for their drop: the child is killed (`kill_on_drop`) before the directory it
/// writes to is deleted, because the fields drop in declaration order.
#[derive(Debug)]
pub struct CoderProcess {
    _child: Child,
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    grpc_port: Option<u16>,
    _dir: tempfile::TempDir,
}

impl CoderProcess {
    /// A `TddyRemote/Stream` call over gRPC. The program has subscribed it to its events when this returns.
    pub async fn remote_over_grpc(&self) -> RemoteStream {
        let port = self
            .grpc_port
            .expect("a coder started with stdio_only has no gRPC listener");
        let address = format!("http://127.0.0.1:{port}");
        let mut client = tokio::time::timeout(WAIT, TddyRemoteClient::connect(address.clone()))
            .await
            .unwrap_or_else(|_| panic!("connect to {address} timed out"))
            .unwrap_or_else(|error| panic!("connect to {address}: {error}"));
        let (intents, outgoing) = mpsc::channel(CHANNEL_CAPACITY);
        let stream = client
            .stream(Request::new(ReceiverStream::new(outgoing)))
            .await
            .expect("start TddyRemote/Stream over gRPC")
            .into_inner();
        RemoteStream::over_grpc(intents, stream)
    }

    /// The `TddyRemote/Stream` call over the program's stdin and stdout. The program sees it with the first intent sent.
    ///
    /// Panics on a second use: the pipes belong to the first call.
    pub fn remote_over_stdio(&mut self) -> RemoteStream {
        let stdin = self
            .stdin
            .take()
            .expect("the stdio pipes belong to the first call");
        let stdout = self
            .stdout
            .take()
            .expect("the stdio pipes belong to the first call");
        RemoteStream::over_stdio(stdio::open_call(
            stdout,
            stdin,
            "tddy.v1.TddyRemote",
            "Stream",
        ))
    }
}

/// `CARGO_BIN_EXE_*` and `TDDY_GIT_BIN` are relative to the start directory of the test; the child runs in another one.
fn absolute_from_env(name: &str) -> PathBuf {
    let value = std::env::var_os(name).unwrap_or_else(|| {
        panic!("{name} is unset: the suite runs under Bazel, which names the binary")
    });
    let path = PathBuf::from(value);
    if path.is_absolute() {
        path
    } else {
        std::env::current_dir()
            .expect("the start directory of the test")
            .join(path)
    }
}

fn path_text(path: &Path) -> String {
    path.to_str()
        .unwrap_or_else(|| panic!("{} is not UTF-8", path.display()))
        .to_string()
}

/// The repository the workflow works in: a commit on `master` and an `origin` that holds `origin/master`, as the workflow
/// makes a worktree of it.
fn create_repository(git: &Path, repo: &Path) {
    std::fs::create_dir_all(repo).expect("create the repository directory");
    let run = |args: &[&str]| {
        let output = std::process::Command::new(git)
            .args(args)
            .current_dir(repo)
            .output()
            .unwrap_or_else(|error| panic!("run git {args:?}: {error}"));
        assert!(output.status.success(), "git {args:?} failed: {output:?}");
    };
    run(&["init"]);
    run(&["config", "user.email", "test@test.com"]);
    run(&["config", "user.name", "Test"]);
    std::fs::write(repo.join("README"), "initial").expect("write README");
    run(&["add", "README"]);
    run(&["commit", "-m", "initial"]);
    run(&["branch", "-M", "master"]);
    run(&["remote", "add", "origin", path_text(repo).as_str()]);
    run(&["push", "-u", "origin", "master"]);
}

/// The port the program announces once its gRPC listener is bound: a readiness signal, so the connect that follows needs
/// no retry. Fails at once, with the program's stderr, when the program exits first.
async fn announced_grpc_port(child: &mut Child, log: &Path, stderr: &Path) -> u16 {
    let found = tokio::time::timeout(WAIT, async {
        loop {
            if let Some(status) = child.try_wait().expect("poll the program") {
                panic!(
                    "tddy-coder exited with {status} before it announced its gRPC port:\n{}",
                    read_text(stderr)
                );
            }
            let contents = tokio::fs::read_to_string(log).await.unwrap_or_default();
            if let Some(port) = announced_port_in(&contents) {
                return port;
            }
            tokio::time::sleep(Duration::from_millis(20)).await;
        }
    })
    .await;
    found.unwrap_or_else(|_| {
        panic!(
            "no `{ANNOUNCEMENT}` line in {} within {WAIT:?}; stderr:\n{}",
            log.display(),
            read_text(stderr)
        )
    })
}

/// The port in the first complete line that announces one. A line still being written is left for the next look, as half
/// of a port number reads as another port.
fn announced_port_in(log: &str) -> Option<u16> {
    log.split_inclusive('\n')
        .filter(|line| line.ends_with('\n'))
        .find_map(announced_port)
}

fn announced_port(line: &str) -> Option<u16> {
    let address = line.split(ANNOUNCEMENT).nth(1)?.trim();
    address
        .parse::<SocketAddr>()
        .ok()
        .map(|address| address.port())
}

fn read_text(path: &Path) -> String {
    std::fs::read_to_string(path).unwrap_or_default()
}

#[cfg(test)]
mod tests {
    use super::*;
    use pretty_assertions::assert_eq;

    #[test]
    fn the_announced_port_is_read_from_a_complete_line() {
        // Given
        let log = "INFO starting\nINFO gRPC server listening on 0.0.0.0:40123\n";

        // When
        let port = announced_port_in(log);

        // Then
        assert_eq!(port, Some(40123));
    }

    #[test]
    fn a_half_written_announcement_is_not_read_yet() {
        // Given a line the program is still writing
        let log = "INFO gRPC server listening on 0.0.0.0:4012";

        // When
        let port = announced_port_in(log);

        // Then
        assert_eq!(port, None);
    }
}
