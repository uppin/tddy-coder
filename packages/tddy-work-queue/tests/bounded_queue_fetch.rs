//! The work queue's fetches are bounded and cannot prompt (`#deaf-peer` 5/5).
//!
//! 2026-12-19, 22 `git fetch origin --prune --quiet` processes from the queue's commit-flow reads
//! hung for hours on a locked SSH key. The queue now runs its fetches through `tddy-git`'s bounded
//! remote-git runner (#deaf-peer 1/5). A checkout's `origin` is served by a
//! `remote.origin.uploadpack` script — the program git runs to serve a fetch — so a remote that
//! never answers, or one that reports how it was started, needs no network. The never-answering
//! script blocks on a FIFO the fixture releases on drop. No test sleeps.

use std::fs;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::mpsc;
use std::time::{Duration, Instant};

use tddy_work_queue::commit_flow::CommitFlow;
use tddy_work_queue::git_ops::fetch_ref;

/// The bound every test in this binary runs remote git under (process-wide, set once). Wide enough
/// that a starved host (20 sandboxed runs in parallel) still gets git to the upload-pack stub
/// before the bound kills the fetch: `queue_fetches_run_ssh_in_batch_mode` reads what the stub wrote.
const THE_BOUND: Duration = Duration::from_secs(10);
/// Far past the bound: a fetch still running here was never bounded.
const AN_UNBOUNDED_FETCH: Duration = Duration::from_secs(60);

fn with_the_bound() {
    tddy_git::set_git_network_timeout(THE_BOUND);
}

fn git(dir: &Path, args: &[&str]) {
    let out = Command::new("git")
        .current_dir(dir)
        .args(args)
        .env("GIT_AUTHOR_NAME", "dev")
        .env("GIT_AUTHOR_EMAIL", "dev@example.com")
        .env("GIT_COMMITTER_NAME", "dev")
        .env("GIT_COMMITTER_EMAIL", "dev@example.com")
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A queue clone whose `origin` is a real bare repository served by an upload-pack script.
struct AQueueClone {
    _root: tempfile::TempDir,
    clone: PathBuf,
    release: Option<PathBuf>,
}

impl AQueueClone {
    fn served_by(root: tempfile::TempDir, upload_pack: &str, release: Option<PathBuf>) -> Self {
        let origin = root.path().join("origin.git");
        let clone = root.path().join("clone");
        fs::create_dir_all(&origin).unwrap();
        fs::create_dir_all(&clone).unwrap();
        git(&origin, &["init", "--bare", "-q", "-b", "master"]);
        git(&clone, &["init", "-q", "-b", "master"]);
        git(&clone, &["commit", "-q", "--allow-empty", "-m", "first"]);
        git(
            &clone,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(
            &clone,
            &["push", "-q", "origin", "master", "master:feat/one"],
        );
        let script = root.path().join("upload-pack");
        tddy_sandbox_fixtures::executable_script::write_executable_script(
            &script,
            &format!("#!/bin/sh\n{upload_pack}\n"),
        );
        git(
            &clone,
            &[
                "config",
                "remote.origin.uploadpack",
                script.to_str().unwrap(),
            ],
        );
        Self {
            _root: root,
            clone,
            release,
        }
    }

    fn whose_origin_never_answers() -> Self {
        let root = tempfile::tempdir().unwrap();
        let fifo = root.path().join("release");
        assert!(Command::new("mkfifo")
            .arg(&fifo)
            .status()
            .unwrap()
            .success());
        let upload_pack = format!("read _ < '{}'", fifo.display());
        Self::served_by(root, &upload_pack, Some(fifo))
    }

    /// An `origin` that writes the `GIT_SSH_COMMAND` it was started with to a file, then refuses.
    fn whose_origin_reports_its_ssh_command() -> (Self, PathBuf) {
        let root = tempfile::tempdir().unwrap();
        let report = root.path().join("ssh-command");
        let upload_pack = format!("echo \"$GIT_SSH_COMMAND\" > '{}'\nexit 1", report.display());
        (Self::served_by(root, &upload_pack, None), report)
    }
}

impl Drop for AQueueClone {
    fn drop(&mut self) {
        if let Some(fifo) = &self.release {
            // Read-write, so the open never waits; closing it hands a blocked reader its EOF.
            let _ = fs::OpenOptions::new().read(true).write(true).open(fifo);
        }
    }
}

/// Run `fetch` on a thread of its own and wait at most [`AN_UNBOUNDED_FETCH`] for it.
fn a_fetch_that_must_end<T: Send + 'static>(
    fetch: impl FnOnce() -> T + Send + 'static,
) -> (T, Duration) {
    let started = Instant::now();
    let (done, ended) = mpsc::channel();
    std::thread::spawn(move || {
        let _ = done.send(fetch());
    });
    let outcome = ended
        .recv_timeout(AN_UNBOUNDED_FETCH)
        .expect("the fetch is still running: nothing bounded it");
    (outcome, started.elapsed())
}

#[test]
fn a_commit_flow_fetch_from_a_remote_that_never_answers_fails_at_the_bound() {
    // Given a queue clone whose origin never answers, under the bound
    with_the_bound();
    let repo = AQueueClone::whose_origin_never_answers();
    let clone = repo.clone.clone();

    // When the commit flow fetches
    let (fetched, took) = a_fetch_that_must_end(move || CommitFlow::new(clone).fetch());

    // Then it fails at the bound, saying the fetch was killed for not answering
    let refusal = fetched.expect_err("a fetch nobody answers must fail").0;
    assert!(
        refusal.contains(&format!("no answer within {} s", THE_BOUND.as_secs()))
            && refusal.contains("killed"),
        "{refusal}"
    );
    assert!(
        took >= THE_BOUND,
        "it waited the bound out first ({took:?})"
    );
}

#[test]
fn a_single_ref_fetch_from_a_remote_that_never_answers_fails_at_the_bound() {
    // Given a queue clone whose origin never answers, under the bound
    with_the_bound();
    let repo = AQueueClone::whose_origin_never_answers();
    let clone = repo.clone.clone();

    // When one branch is fetched for a pull or rebase
    let (fetched, _) = a_fetch_that_must_end(move || fetch_ref(&clone, "origin", "feat/one"));

    // Then it fails at the bound
    let refusal = format!("{}", fetched.expect_err("a fetch nobody answers must fail"));
    assert!(
        refusal.contains(&format!("no answer within {} s", THE_BOUND.as_secs())),
        "{refusal}"
    );
}

#[test]
fn queue_fetches_run_ssh_in_batch_mode() {
    // Given a queue clone whose origin reports the ssh command it was started with
    with_the_bound();
    let (repo, report) = AQueueClone::whose_origin_reports_its_ssh_command();
    let clone = repo.clone.clone();

    // When the commit flow fetches
    let (fetched, took) = a_fetch_that_must_end(move || CommitFlow::new(clone).fetch());

    // Then ssh would have run in batch mode, unable to prompt
    let ssh = fs::read_to_string(&report).unwrap_or_else(|e| {
        panic!("the upload-pack ran and reported: {e}; the fetch ended after {took:?} with {fetched:?}")
    });
    assert!(
        ssh.contains("-o BatchMode=yes"),
        "GIT_SSH_COMMAND was {ssh:?}"
    );
}
