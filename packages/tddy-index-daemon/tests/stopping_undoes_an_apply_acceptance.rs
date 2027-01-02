//! A daemon asked to stop while an apply is under way undoes the apply, and then stops.
//!
//! The moment that matters is the compile gate: it lasts for minutes, and the run says nothing and
//! asks nothing while it does, so a daemon that only closed its connections went on building until
//! somebody killed it outright — with the plan's edits in the tree.
//!
//! The real binary is spawned, because what is under test is what a process does with a signal. Its
//! language server is `fake_lsp`, which a test-binary move asks nothing.

use std::io::{BufRead, BufReader};
use std::net::TcpStream;
use std::path::{Path, PathBuf};
use std::process::{Child, Command, ExitStatus, Stdio};
use std::time::{Duration, Instant};

use tddy_index_daemon_interface::proto::code_index::{ApplyRequest, RestructureEvent};
use tddy_index_daemon_interface::proto::tonic_code_index::code_index_service_client::CodeIndexServiceClient;

/// Long enough for what a test waits for on a loaded machine — a daemon to start, a small crate to
/// be checked — and short enough that a hang fails the suite rather than stalling it.
const LONG_ENOUGH: Duration = Duration::from_secs(60);

/// How long the daemon has to end once asked. Less than the 30 seconds between a compile check's
/// heartbeats, at which a run notices by itself that its caller is gone: a daemon that left it to that
/// would end too, half a minute late.
const SOONER_THAN_A_HEARTBEAT: Duration = Duration::from_secs(20);

const GOLDEN: &str = "crates/origin/tests/golden.rs";
const MOVED_GOLDEN: &str = "crates/destination/tests/golden.rs";

/// Where the build that never ends writes the port it listens on for as long as it lives.
const THE_BUILDS_PORT: &str = "the-builds-port";

/// The daemon under test, killed when a test ends without having stopped it.
struct AServingDaemon {
    process: Child,
    address: String,
}

impl Drop for AServingDaemon {
    fn drop(&mut self) {
        let _ = self.process.kill();
        let _ = self.process.wait();
    }
}

fn the_index_daemon() -> PathBuf {
    if let Some(from_bazel) = std::env::var_os("CARGO_BIN_EXE_tddy-index-daemon") {
        return PathBuf::from(from_bazel);
    }
    let mut candidate = std::env::current_exe().expect("the test executable's own path");
    candidate.pop();
    if candidate.ends_with("deps") {
        candidate.pop();
    }
    candidate.join("tddy-index-daemon")
}

/// A daemon serving gRPC on a port of its own, its language server the fake.
fn a_serving_daemon() -> AServingDaemon {
    // Bazel: the toolchain's cargo and rustfmt on PATH for the apply's compile gate; a no-op under cargo.
    tddy_workspace_bins::toolchain::toolchain_on_path();
    let mut process = Command::new(the_index_daemon())
        .args(["--grpc", "127.0.0.1:0", "--rust-analyzer"])
        .arg(tddy_workspace_bins::absolute_program(env!(
            "CARGO_BIN_EXE_fake_lsp"
        )))
        .env("TDDY_GIT_BIN", tddy_workspace_bins::git_stub::program())
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::piped())
        .spawn()
        .expect("the daemon starts");
    let stderr = process.stderr.take().expect("its stderr is piped");
    let (said, lines) = std::sync::mpsc::channel::<String>();
    // Read to the end: a full pipe would block the daemon.
    std::thread::spawn(move || {
        for line in BufReader::new(stderr).lines().map_while(Result::ok) {
            let _ = said.send(line);
        }
    });
    let deadline = Instant::now() + LONG_ENOUGH;
    let address = loop {
        let line = lines
            .recv_timeout(deadline.saturating_duration_since(Instant::now()))
            .expect("the daemon announces its address");
        if let Some((_, address)) = line.split_once("listening on ") {
            break address.trim().to_string();
        }
    };
    AServingDaemon { process, address }
}

/// Two crates and a test binary `origin` can lose to `destination`, whose build script never ends
/// once the binary is there: the check before the plan passes, and the one after it lasts for ever.
fn a_workspace_whose_check_never_ends_after_the_move() -> tempfile::TempDir {
    let workspace = tempfile::tempdir().expect("a temporary workspace");
    let port = workspace.path().join(THE_BUILDS_PORT);
    // It names a file that does not exist, so cargo runs it at every check: a move keeps a file's time,
    // and cargo would see nothing newer.
    let build_script = format!(
        "fn main() {{\n    println!(\"cargo:rerun-if-changed=no-such-file\");\n    if !std::path::Path::new(\"tests/golden.rs\").exists() {{\n        return;\n    }}\n    \
         let held = std::net::TcpListener::bind(\"127.0.0.1:0\").unwrap();\n    \
         let port = held.local_addr().unwrap().port().to_string();\n    \
         std::fs::write({port:?}, format!(\"{{port}}\\n\")).unwrap();\n    \
         for _ in held.incoming() {{}}\n}}\n"
    );
    for (path, text) in [
        (
            "Cargo.toml",
            "[workspace]\nresolver = \"2\"\nmembers = [\"crates/origin\", \"crates/destination\"]\n",
        ),
        (
            "crates/origin/Cargo.toml",
            "[package]\nname = \"origin\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        ("crates/origin/src/lib.rs", ""),
        (GOLDEN, "#[test]\nfn golden() {\n    assert_eq!(1, 1);\n}\n"),
        (
            "crates/destination/Cargo.toml",
            "[package]\nname = \"destination\"\nversion = \"0.1.0\"\nedition = \"2021\"\n",
        ),
        ("crates/destination/src/lib.rs", ""),
        ("crates/destination/build.rs", build_script.as_str()),
        (
            "plan.jsonl",
            "{\"v\":1,\"snapshot\":{}}\n{\"op\":\"move_test_binary_to_crate\",\"anchor\":{\"kind\":\
             \"symbol\",\"file\":\"crates/origin/tests/golden.rs\",\"path\":\"golden\"},\"to\":\
             \"crates/destination\"}\n",
        ),
    ] {
        let absolute = workspace.path().join(path);
        std::fs::create_dir_all(absolute.parent().unwrap()).unwrap();
        std::fs::write(absolute, text).unwrap();
    }
    for args in [
        vec!["init", "--quiet"],
        vec!["add", "--all"],
        vec![
            "-c",
            "user.name=tddy tests",
            "-c",
            "user.email=tests@example.invalid",
            "-c",
            "commit.gpgsign=false",
            "commit",
            "--quiet",
            "--message",
            "baseline",
        ],
    ] {
        let status = tddy_workspace_bins::git_stub::command()
            .args(&args)
            .current_dir(workspace.path())
            .status()
            .expect("git runs");
        assert!(status.success(), "git {args:?} failed");
    }
    workspace
}

/// The port the build that never ends holds, once it is running. Reads the apply's `events` meanwhile,
/// as its caller does, so a run that ends before that build starts says why.
async fn the_port_of_the_running_build(
    workspace: &Path,
    events: &mut tonic::Streaming<RestructureEvent>,
) -> u16 {
    let mut said = Vec::new();
    let deadline = Instant::now() + LONG_ENOUGH;
    while Instant::now() < deadline {
        let written = std::fs::read_to_string(workspace.join(THE_BUILDS_PORT)).unwrap_or_default();
        // The newline says the port was written whole.
        if let Some(port) = written.strip_suffix('\n') {
            return port.parse().expect("a port");
        }
        if let Ok(heard) = tokio::time::timeout(Duration::from_millis(20), events.message()).await {
            match heard {
                Ok(Some(event)) => said.push(event),
                ended => panic!("the run ended before its last check: {ended:?}, after {said:#?}"),
            }
        }
    }
    panic!("the check after the move never started; the run said {said:#?}");
}

fn ask_to_stop(daemon: &AServingDaemon) {
    let sent = Command::new("sh")
        .args(["-c", "kill -TERM \"$0\"", &daemon.process.id().to_string()])
        .status()
        .expect("a shell runs");
    assert!(sent.success(), "SIGTERM was not delivered");
}

/// How the daemon ended, or `None` when it is still running after [`SOONER_THAN_A_HEARTBEAT`].
async fn the_end_of(daemon: &mut AServingDaemon) -> Option<ExitStatus> {
    let deadline = Instant::now() + SOONER_THAN_A_HEARTBEAT;
    while Instant::now() < deadline {
        if let Some(status) = daemon.process.try_wait().expect("the daemon is waited on") {
            return Some(status);
        }
        tokio::time::sleep(Duration::from_millis(20)).await;
    }
    None
}

#[tokio::test(flavor = "multi_thread")]
async fn sigterm_during_the_compile_gate_ends_the_build_and_undoes_the_apply() {
    // Given a daemon applying a plan, in the check after its only operation
    let workspace = a_workspace_whose_check_never_ends_after_the_move();
    let mut daemon = a_serving_daemon();
    let mut client = CodeIndexServiceClient::connect(format!("http://{}", daemon.address))
        .await
        .expect("the daemon answers");
    let mut events = client
        .apply(ApplyRequest {
            workspace_root: workspace.path().to_string_lossy().to_string(),
            plan: workspace
                .path()
                .join("plan.jsonl")
                .to_string_lossy()
                .to_string(),
            dry_run: false,
            resume: false,
            from: None,
            stop_after: None,
        })
        .await
        .expect("the apply starts")
        .into_inner();
    let build = the_port_of_the_running_build(workspace.path(), &mut events).await;
    assert!(workspace.path().join(MOVED_GOLDEN).exists());

    // When the daemon is asked to stop
    ask_to_stop(&daemon);

    // Then it stops of its own accord
    let end = the_end_of(&mut daemon).await;
    assert!(
        end.is_some_and(|status| status.success()),
        "the daemon ended as {end:?}"
    );
    // And the move is undone, and the build went with it
    assert!(workspace.path().join(GOLDEN).exists());
    assert!(!workspace.path().join(MOVED_GOLDEN).exists());
    assert!(
        TcpStream::connect(("127.0.0.1", build)).is_err(),
        "the gate's build is still running"
    );
}
