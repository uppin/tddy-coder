//! The `tddy-coder` program, started with the stub agent in a git repository of its own.

use std::fs::File;
use std::future::Future;
use std::net::SocketAddr;
use std::path::{Path, PathBuf};
use std::process::Stdio;
use std::time::Duration;

use portable_pty::CommandBuilder;
use tokio::process::{Child, ChildStdin, ChildStdout, Command};
use tokio::sync::mpsc;
use tokio_stream::wrappers::ReceiverStream;
use tonic::transport::{Channel, Endpoint};
use tonic::Request;

use tddy_e2e_wire::remote::tddy_remote_client::TddyRemoteClient;
use tddy_e2e_wire::terminal::terminal_service_client::TerminalServiceClient;

use crate::own_terminal::{self, ChildInATerminal};
use crate::remote_stream::{RemoteStream, CHANNEL_CAPACITY};
use crate::stdio;
use crate::terminal::Terminal;

/// How long a start or a connect may take before it fails.
const WAIT: Duration = Duration::from_secs(10);
/// How often the program and its log are looked at.
const POLL: Duration = Duration::from_millis(20);
const ANNOUNCEMENT: &str = "gRPC server listening on ";
/// The variable Bazel sets to the program under test.
const PROGRAM_ENV: &str = "CARGO_BIN_EXE_tddy-coder";
/// The git program the workflow runs: a stub, never the host's git.
const GIT_ENV: &str = "TDDY_GIT_BIN";
/// Keeps the program from drawing its Enter and Stop buttons over the prompt.
const PLAIN_PROMPT_ENV: &str = "TDDY_E2E_NO_ENTER_AFFORDANCE";

/// A `tddy-coder` that runs the stub agent, serves stdio and gRPC, and waits for its feature input.
pub fn a_coder() -> CoderLaunch {
    CoderLaunch::default()
}

/// A participant's place in a LiveKit room, as the program takes it on its command line.
#[derive(Debug, Clone)]
pub struct Seat {
    pub url: String,
    pub room: String,
    pub identity: String,
    pub token: String,
}

/// How a `tddy-coder` is to be started.
#[derive(Debug, Default)]
pub struct CoderLaunch {
    recipe: Option<String>,
    prompt: Option<String>,
    stdio_only: bool,
    mouse: bool,
    plain_prompt: bool,
    daemon: bool,
    seat: Option<Seat>,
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

    /// The terminal reports mouse events to the program.
    pub fn mouse(mut self) -> Self {
        self.mouse = true;
        self
    }

    /// The terminal draws no button over the text of the prompt, so a long text reads without gaps.
    pub fn plain_prompt(mut self) -> Self {
        self.plain_prompt = true;
        self
    }

    /// The mode the daemon starts it in: no terminal and no stdio.
    pub fn daemon(mut self) -> Self {
        self.daemon = true;
        self
    }

    /// The program joins a LiveKit room too. It does so on its own time: a client waits for it in the room.
    pub fn in_room(mut self, seat: Seat) -> Self {
        self.seat = Some(seat);
        self
    }

    /// Starts the program and returns once every transport asked for is ready.
    ///
    /// The kernel picks the gRPC port (`--grpc 0`) and the program announces it in its log, so nothing is probed and no
    /// other process can take it.
    pub async fn start(self) -> CoderProcess {
        let place = Workplace::new();
        let stderr = File::create(&place.stderr).expect("create the stderr file");
        let mut child = Command::new(&place.program)
            .current_dir(&place.repo)
            .env_clear()
            .envs(self.environment(&place))
            .args(self.arguments(&place, true))
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .stderr(Stdio::from(stderr))
            .kill_on_drop(true)
            .spawn()
            .unwrap_or_else(|error| panic!("start {}: {error}", place.program.display()));
        let stdin = child.stdin.take();
        let stdout = child.stdout.take();
        let mut program = Program::Piped(child);
        // In daemon mode the program announces no port: its clients are in the room.
        let grpc_port = if self.stdio_only || self.daemon {
            None
        } else {
            Some(announced_grpc_port(&mut program, &place).await)
        };

        CoderProcess {
            program,
            stdin,
            stdout,
            grpc_port,
            seat: self.seat,
            place,
        }
    }

    /// Starts the program in a terminal of its own, as a person does, and returns that terminal. Clients reach it over
    /// gRPC; it serves no stdio, as the terminal takes its place.
    pub async fn start_in_a_terminal(self) -> (CoderProcess, Terminal) {
        let place = Workplace::new();
        let mut command = CommandBuilder::new(&place.program);
        command.cwd(&place.repo);
        command.env_clear();
        for (name, value) in self.environment(&place) {
            command.env(name, value);
        }
        command.env("TERM", "xterm-256color");
        command.args(self.arguments(&place, false));
        let (child, terminal) = own_terminal::start(command);
        let mut program = Program::InATerminal(child);
        let grpc_port = announced_grpc_port(&mut program, &place).await;
        let coder = CoderProcess {
            program,
            stdin: None,
            stdout: None,
            grpc_port: Some(grpc_port),
            seat: self.seat,
            place,
        };
        (coder, terminal)
    }

    fn environment(&self, place: &Workplace) -> Vec<(&'static str, PathBuf)> {
        let mut environment = vec![
            ("HOME", place.dir.path().to_path_buf()),
            (GIT_ENV, place.git.clone()),
        ];
        if self.plain_prompt {
            environment.push((PLAIN_PROMPT_ENV, PathBuf::from("1")));
        }
        environment
    }

    fn arguments(&self, place: &Workplace, stdio: bool) -> Vec<String> {
        let mut args = vec!["--agent".to_string(), "stub".to_string()];
        if self.daemon {
            args.push("--daemon".to_string());
        } else if stdio {
            args.push("--stdio".to_string());
        }
        if !self.stdio_only {
            args.extend(["--grpc", "0"].map(String::from));
        }
        args.extend(["--tddy-data-dir".to_string(), path_text(&place.data)]);
        args.extend(["--session-dir".to_string(), path_text(&place.session)]);
        if let Some(seat) = &self.seat {
            for (flag, value) in [
                ("--livekit-url", &seat.url),
                ("--livekit-room", &seat.room),
                ("--livekit-identity", &seat.identity),
                ("--livekit-token", &seat.token),
            ] {
                args.extend([flag.to_string(), value.clone()]);
            }
        }
        if self.mouse {
            args.push("--mouse".to_string());
        }
        if let Some(recipe) = &self.recipe {
            args.extend(["--recipe".to_string(), recipe.clone()]);
        }
        if let Some(prompt) = &self.prompt {
            args.extend(["--prompt".to_string(), prompt.clone()]);
        }
        args
    }
}

/// The programs and directories of one start.
#[derive(Debug)]
struct Workplace {
    program: PathBuf,
    git: PathBuf,
    repo: PathBuf,
    data: PathBuf,
    session: PathBuf,
    stderr: PathBuf,
    dir: tempfile::TempDir,
}

impl Workplace {
    fn new() -> Self {
        let git = absolute_from_env(GIT_ENV);
        let dir = tempfile::Builder::new()
            .prefix("tddy-e2e-coder-")
            .tempdir()
            .expect("a temporary directory");
        let repo = dir.path().join("repo");
        let data = dir.path().join("data");
        create_repository(&git, &repo);
        std::fs::create_dir_all(&data).expect("create the data directory");
        Self {
            program: absolute_from_env(PROGRAM_ENV),
            git,
            repo,
            data,
            session: dir.path().join("session"),
            stderr: dir.path().join("stderr.log"),
            dir,
        }
    }

    /// What the program wrote to stderr, which it moves into its log directory once it has one.
    fn last_words(&self) -> String {
        let logs = self.session.join("logs");
        [
            &self.stderr,
            &logs.join("stdio_stderr.log"),
            &logs.join("daemon_stderr.log"),
        ]
        .into_iter()
        .map(|path| read_text(path))
        .collect()
    }
}

/// The started program. Dropping it stops it.
#[derive(Debug)]
enum Program {
    Piped(Child),
    InATerminal(ChildInATerminal),
}

impl Program {
    /// How it ended, when it has.
    fn ended(&mut self) -> Option<String> {
        match self {
            Program::Piped(child) => child
                .try_wait()
                .expect("poll the program")
                .map(|status| status.to_string()),
            Program::InATerminal(child) => child.ended(),
        }
    }

    /// Waits for `ready`. Panics with what the program wrote to stderr when the program ends first, or when `ready` takes
    /// longer than `limit`; `what` names it in the message.
    async fn runs_until<T>(
        &mut self,
        place: &Workplace,
        what: &str,
        limit: Duration,
        ready: impl Future<Output = T>,
    ) -> T {
        let end = async {
            loop {
                if let Some(status) = self.ended() {
                    return status;
                }
                tokio::time::sleep(POLL).await;
            }
        };
        tokio::select! {
            outcome = tokio::time::timeout(limit, ready) => outcome.unwrap_or_else(|_| {
                panic!("tddy-coder did not {what} within {limit:?}:\n{}", place.last_words())
            }),
            status = end => {
                panic!("tddy-coder ended ({status}) and did not {what}:\n{}", place.last_words())
            }
        }
    }
}

/// A running `tddy-coder`. Dropping it stops the program and deletes its repository, data and session.
///
/// `program` comes before `place`, as fields drop in declaration order: the program is killed before the directory it writes
/// to is deleted.
#[derive(Debug)]
pub struct CoderProcess {
    program: Program,
    stdin: Option<ChildStdin>,
    stdout: Option<ChildStdout>,
    grpc_port: Option<u16>,
    seat: Option<Seat>,
    place: Workplace,
}

impl CoderProcess {
    /// Its place in the LiveKit room it was started for.
    ///
    /// Panics when it was started for none.
    pub fn seat(&self) -> &Seat {
        self.seat
            .as_ref()
            .expect("a coder started without in_room has no place in a room")
    }

    /// Waits for `ready`, which another rig sees from outside the program. Panics with what the program wrote to stderr when
    /// it ends first, or when `ready` takes longer than `limit`; `what` completes "tddy-coder did not …".
    pub async fn runs_until<T>(
        &mut self,
        what: &str,
        limit: Duration,
        ready: impl Future<Output = T>,
    ) -> T {
        self.program
            .runs_until(&self.place, what, limit, ready)
            .await
    }

    /// A `TddyRemote/Stream` call over gRPC. The program has subscribed it to its events when this returns.
    pub async fn remote_over_grpc(&self) -> RemoteStream {
        let mut client = TddyRemoteClient::new(self.connect().await);
        let (intents, outgoing) = mpsc::channel(CHANNEL_CAPACITY);
        let stream = client
            .stream(Request::new(ReceiverStream::new(outgoing)))
            .await
            .expect("start TddyRemote/Stream over gRPC")
            .into_inner();
        RemoteStream::over_grpc(intents, stream)
    }

    /// A terminal of its own, as each client gets, attached over gRPC. It has 24 rows of 80 columns until it is resized.
    pub async fn terminal(&self) -> Terminal {
        let mut client = TerminalServiceClient::new(self.connect().await);
        let (input, outgoing) = mpsc::channel(CHANNEL_CAPACITY);
        let output = client
            .stream_terminal_io(Request::new(ReceiverStream::new(outgoing)))
            .await
            .expect("start TerminalService/StreamTerminalIO over gRPC")
            .into_inner();
        Terminal::over_grpc(input, output)
    }

    async fn connect(&self) -> Channel {
        let port = self
            .grpc_port
            .expect("a coder started with stdio_only or in daemon mode announces no gRPC port");
        let endpoint = Endpoint::from_shared(format!("http://127.0.0.1:{port}"))
            .expect("a loopback address is a URI")
            .connect_timeout(WAIT);
        endpoint
            .connect()
            .await
            .unwrap_or_else(|error| panic!("connect to {}: {error}", endpoint.uri()))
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
/// no retry.
async fn announced_grpc_port(program: &mut Program, place: &Workplace) -> u16 {
    let log = place.session.join("logs").join("debug.log");
    let announced = async {
        loop {
            let contents = tokio::fs::read_to_string(&log).await.unwrap_or_default();
            if let Some(port) = announced_port_in(&contents) {
                return port;
            }
            tokio::time::sleep(POLL).await;
        }
    };
    program
        .runs_until(place, "announce its gRPC port", WAIT, announced)
        .await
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
