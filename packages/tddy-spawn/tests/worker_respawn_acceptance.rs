//! Acceptance: a spawn worker that dies is reaped, reported naming how it ended, and replaced on the
//! next request; a request it had already been sent stays failed.
//!
//! The 2026-12-26 incident: a stray `pkill` SIGTERMed Tddy Desktop's spawn worker, nobody reaped it,
//! and every clone after it — every new project — failed with "spawn worker pid=… exited; request N
//! not sent" until the app was restarted.
//!
//! The worker runs as a real process here: `spawn_worker_host`, a test binary that does what
//! `tddy-daemon` and `tddy-desktop` do first thing in `main`, started through the same
//! `WorkerCommand` the daemon uses. Clones run a fake `git` placed on the child's `PATH` through the
//! request's own environment, as the current OS user, so nothing needs root or the network.
//!
//! Feature docs: packages/tddy-spawn/docs/spawn-worker.md
#![cfg(unix)]

use std::collections::BTreeMap;
use std::os::unix::fs::PermissionsExt;
use std::path::Path;
use std::sync::{mpsc, Condvar, Mutex, OnceLock};
use std::time::{Duration, Instant};

use tddy_spawn::spawn_worker::{CloneRequest, SpawnClient, WorkerCommand, WorkerEvent};

/// How long a worker's death takes to be reaped and reported. Generous: it bounds a hang, it is
/// not a speed claim.
const REPORTED_WITHIN: Duration = Duration::from_secs(30);

// ---------------------------------------------------------------------------------------------
// The daemon's log, as the test sees it
// ---------------------------------------------------------------------------------------------

/// Every record logged in this test process, the worker's relayed ones included.
struct Captured {
    records: Mutex<Vec<(log::Level, String)>>,
    arrived: Condvar,
}

impl log::Log for Captured {
    fn enabled(&self, _: &log::Metadata<'_>) -> bool {
        true
    }

    fn log(&self, record: &log::Record<'_>) {
        self.records
            .lock()
            .unwrap()
            .push((record.level(), record.args().to_string()));
        self.arrived.notify_all();
    }

    fn flush(&self) {}
}

fn the_log() -> &'static Captured {
    static LOG: OnceLock<&'static Captured> = OnceLock::new();
    LOG.get_or_init(|| {
        let captured: &'static Captured = Box::leak(Box::new(Captured {
            records: Mutex::new(Vec::new()),
            arrived: Condvar::new(),
        }));
        log::set_logger(captured).expect("this test binary installs the only logger");
        log::set_max_level(log::LevelFilter::Debug);
        captured
    })
}

impl Captured {
    /// The first record at `level` containing every one of `needles`, waiting for it to be logged.
    fn wait_for(&self, level: log::Level, needles: &[&str]) -> String {
        let deadline = Instant::now() + REPORTED_WITHIN;
        let mut records = self.records.lock().unwrap();
        loop {
            if let Some((_, message)) = records.iter().find(|(logged, message)| {
                *logged == level && needles.iter().all(|needle| message.contains(needle))
            }) {
                return message.clone();
            }
            let left = deadline.saturating_duration_since(Instant::now());
            assert!(
                !left.is_zero(),
                "no {level} record containing {needles:?} within {REPORTED_WITHIN:?}; logged:\n{}",
                records
                    .iter()
                    .map(|(level, message)| format!("{level} {message}"))
                    .collect::<Vec<_>>()
                    .join("\n")
            );
            records = self.arrived.wait_timeout(records, left).unwrap().0;
        }
    }
}

// ---------------------------------------------------------------------------------------------
// A worker process
// ---------------------------------------------------------------------------------------------

fn the_current_os_user() -> String {
    let output = std::process::Command::new("id")
        .arg("-un")
        .output()
        .unwrap();
    String::from_utf8(output.stdout).unwrap().trim().to_string()
}

/// A `git` that sleeps `$FAKE_GIT_SLEEP` seconds, then creates its destination (its last argument).
fn a_fake_git_in(dir: &Path) {
    let git = dir.join("git");
    std::fs::write(
        &git,
        "#!/bin/sh\n\
         sleep \"${FAKE_GIT_SLEEP:-0}\"\n\
         for last; do :; done\n\
         mkdir -p \"$last\"\n",
    )
    .unwrap();
    std::fs::set_permissions(&git, std::fs::Permissions::from_mode(0o755)).unwrap();
}

struct AWorkerProcess {
    client: SpawnClient,
    fake_git_dir: tempfile::TempDir,
    repos: tempfile::TempDir,
}

/// A worker process started the way the daemon starts its own, from the test host binary.
fn a_worker_process() -> AWorkerProcess {
    the_log();
    let host = tddy_workspace_bins::absolute_program(env!("CARGO_BIN_EXE_spawn_worker_host"));
    let client = SpawnClient::start(WorkerCommand::new(
        host,
        // Plain `git`, so each clone finds the fake on its own request's `PATH`.
        tddy_git_exec_contract::GitProgram::new("git"),
    ))
    .expect("the worker process starts");
    let fake_git_dir = tempfile::tempdir().unwrap();
    a_fake_git_in(fake_git_dir.path());
    AWorkerProcess {
        client,
        fake_git_dir,
        repos: tempfile::tempdir().unwrap(),
    }
}

impl AWorkerProcess {
    fn a_clone_into(&self, name: &str, sleep_secs: u32) -> CloneRequest {
        let path = format!(
            "{}:{}",
            self.fake_git_dir.path().display(),
            std::env::var("PATH").unwrap_or_default()
        );
        CloneRequest {
            os_user: the_current_os_user(),
            git_url: format!("https://example.invalid/{name}.git"),
            destination: self.destination(name),
            env: BTreeMap::from([
                ("PATH".to_string(), path),
                ("FAKE_GIT_SLEEP".to_string(), sleep_secs.to_string()),
            ]),
        }
    }

    fn destination(&self, name: &str) -> String {
        self.repos.path().join(name).display().to_string()
    }
}

fn terminate(pid: u32) {
    let sent = unsafe { libc::kill(pid as libc::pid_t, libc::SIGTERM) };
    assert_eq!(sent, 0, "SIGTERM reaches pid {pid}");
}

/// Whether any process — a zombie included — still holds `pid`.
fn a_process_holds(pid: u32) -> bool {
    unsafe { libc::kill(pid as libc::pid_t, 0) == 0 }
    || std::io::Error::last_os_error().raw_os_error() != Some(libc::ESRCH)
}

// ---------------------------------------------------------------------------------------------
// Acceptance
// ---------------------------------------------------------------------------------------------

#[test]
fn a_worker_killed_by_sigterm_is_replaced_on_the_next_request() {
    let _fake_git = tddy_workspace_bins::git_stub::path_git_for_this_test();
    // Given — a worker that has cloned, and was then SIGTERMed and reported gone
    let worker = a_worker_process();
    worker
        .client
        .clone_repo(worker.a_clone_into("before", 0))
        .expect("the first worker clones");
    let first = worker.client.worker_pid();
    terminate(first);
    the_log().wait_for(
        log::Level::Error,
        &[format!("spawn worker pid={first} ").as_str()],
    );

    // When — the next clone is asked for
    let cloned = worker.client.clone_repo(worker.a_clone_into("after", 0));

    // Then — a new worker ran it
    cloned.expect("the clone after the worker's death succeeds");
    assert!(
        Path::new(&worker.destination("after")).is_dir(),
        "the clone after the worker's death created its destination"
    );
    let replacement = worker.client.worker_pid();
    assert_ne!(replacement, first, "a new worker serves the next request");
    the_log().wait_for(
        log::Level::Info,
        &[format!("spawn worker pid={replacement} replaces pid={first}").as_str()],
    );
}

#[test]
fn a_dead_worker_is_reaped_and_reported_naming_the_signal_that_killed_it() {
    let _fake_git = tddy_workspace_bins::git_stub::path_git_for_this_test();
    // Given
    let worker = a_worker_process();
    let pid = worker.client.worker_pid();

    // When — the worker is SIGTERMed
    terminate(pid);

    // Then — the daemon's log names how it ended, at error level
    let report = the_log().wait_for(
        log::Level::Error,
        &[format!("spawn worker pid={pid} ").as_str()],
    );
    assert!(
        report.contains("killed by SIGTERM"),
        "the report names the signal: {report}"
    );
    // And it was reaped before it was reported: no zombie holds its pid
    assert!(
        !a_process_holds(pid),
        "the dead worker pid={pid} was reaped, not left a zombie"
    );
}

#[test]
fn a_request_the_dead_worker_was_already_running_fails_and_is_not_sent_again() {
    let _fake_git = tddy_workspace_bins::git_stub::path_git_for_this_test();
    // Given — a clone the worker is running (its `git` started) when the worker is SIGTERMed
    let worker = a_worker_process();
    let pid = worker.client.worker_pid();
    let (started_tx, started_rx) = mpsc::channel();
    let in_flight = {
        let client = worker.client.clone();
        let request = worker.a_clone_into("in-flight", 30);
        std::thread::spawn(move || {
            client.clone_repo_observed(request, |event| {
                if let WorkerEvent::Started { pid } = event {
                    let _ = started_tx.send(pid);
                }
            })
        })
    };
    let git_pid = started_rx
        .recv_timeout(REPORTED_WITHIN)
        .expect("the in-flight clone's git started");

    // When
    terminate(pid);

    // Then — the in-flight clone fails as abandoned; it is never retried on a new worker
    let error = format!("{:#}", in_flight.join().unwrap().unwrap_err());
    assert!(
        error.contains(&format!("spawn worker pid={pid} exited; request"))
            && error.contains("abandoned"),
        "the in-flight request fails naming the worker that died under it: {error}"
    );
    the_log().wait_for(
        log::Level::Error,
        &[format!("spawn worker pid={pid} ").as_str()],
    );
    assert_eq!(
        worker.client.worker_pid(),
        pid,
        "no new worker was started for the abandoned request"
    );
    // The orphaned fake git is this test's own child process's child; stop it rather than let it
    // sleep on.
    unsafe { libc::kill(git_pid as libc::pid_t, libc::SIGKILL) };
}

#[test]
fn the_worker_process_logs_through_the_daemon_log() {
    let _fake_git = tddy_workspace_bins::git_stub::path_git_for_this_test();
    // Given / When — a worker process starts
    let worker = a_worker_process();
    let pid = worker.client.worker_pid();

    // Then — its records arrive in the daemon's log, naming it
    the_log().wait_for(
        log::Level::Info,
        &[
            format!("[spawn worker pid={pid}]").as_str(),
            "spawn_worker: started, waiting for requests",
        ],
    );
}
