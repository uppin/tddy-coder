//! A `git` operation that contacts a remote is bounded, cannot prompt, and has no terminal
//! (`#deaf-peer` 1/5).
//!
//! 2026-12-19 a locked SSH key left three daemon workers inside `git fetch` for ten hours: ssh
//! opened `/dev/tty`, nobody answered, nothing bounded it. These tests stand a local repository's
//! `origin` up behind a `remote.origin.uploadpack` script — the program git runs to serve a fetch —
//! so a remote that never answers, or one that reports what it was started with, needs no network.
//!
//! The never-answering upload-pack blocks on a FIFO the test owns; dropping the fixture opens the
//! FIFO, which releases the script even when the code under test leaked it. No test sleeps.

use std::fs;
use std::os::unix::fs::PermissionsExt;
use std::path::{Path, PathBuf};
use std::process::Command;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::mpsc;
use std::time::{Duration, Instant};

/// The bound every test in this binary runs remote git under. Set once: the bound is process-wide.
const THE_BOUND: Duration = Duration::from_secs(2);

/// Longer than any honest run of a bounded fetch — the bound, the kill, and macOS's slow first
/// exec of a fresh script — so a test that outlives it has found an unbounded fetch.
const AN_UNBOUNDED_FETCH: Duration = Duration::from_secs(30);

fn with_the_bound() {
    tddy_git::set_git_network_timeout(THE_BOUND);
}

fn git(dir: &Path, args: &[&str]) {
    let out = tddy_workspace_bins::git_stub::command()
        .current_dir(dir)
        .args(args)
        .output()
        .expect("git runs");
    assert!(
        out.status.success(),
        "git {}: {}",
        args.join(" "),
        String::from_utf8_lossy(&out.stderr)
    );
}

/// A directory of its own under the system temp dir, removed on drop.
struct Scratch(PathBuf);

impl Scratch {
    fn new() -> Self {
        static NEXT: AtomicUsize = AtomicUsize::new(0);
        let dir = std::env::temp_dir().join(format!(
            "tddy-bounded-remote-git-{}-{}",
            std::process::id(),
            NEXT.fetch_add(1, Ordering::Relaxed)
        ));
        let _ = fs::remove_dir_all(&dir);
        fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }

    fn path(&self) -> &Path {
        &self.0
    }
}

impl Drop for Scratch {
    fn drop(&mut self) {
        let _ = fs::remove_dir_all(&self.0);
    }
}

/// A checkout whose `origin` is a real bare repository served by `upload_pack`.
struct ARepository {
    _scratch: Scratch,
    checkout: PathBuf,
    /// Opened for writing on drop, so a script blocked reading it is released.
    release: Option<PathBuf>,
}

impl ARepository {
    fn served_by(upload_pack: &str, release: Option<PathBuf>, scratch: Scratch) -> Self {
        let origin = scratch.path().join("origin.git");
        let checkout = scratch.path().join("checkout");
        fs::create_dir_all(&origin).unwrap();
        fs::create_dir_all(&checkout).unwrap();
        git(&origin, &["init", "--bare", "-q", "-b", "master"]);
        git(&checkout, &["init", "-q", "-b", "master"]);
        git(&checkout, &["config", "user.email", "t@example.com"]);
        git(&checkout, &["config", "user.name", "T"]);
        git(&checkout, &["commit", "-q", "--allow-empty", "-m", "first"]);
        git(
            &checkout,
            &["remote", "add", "origin", origin.to_str().unwrap()],
        );
        git(&checkout, &["push", "-q", "origin", "master"]);

        let script = scratch.path().join("upload-pack");
        fs::write(&script, format!("#!/bin/sh\n{upload_pack}\n")).unwrap();
        fs::set_permissions(&script, fs::Permissions::from_mode(0o755)).unwrap();
        git(
            &checkout,
            &[
                "config",
                "remote.origin.uploadpack",
                script.to_str().unwrap(),
            ],
        );
        Self {
            _scratch: scratch,
            checkout,
            release,
        }
    }

    /// An `origin` that accepts the connection and never says a word.
    fn whose_origin_never_answers() -> Self {
        let scratch = Scratch::new();
        let fifo = scratch.path().join("release");
        let made = Command::new("mkfifo").arg(&fifo).status().unwrap();
        assert!(made.success(), "mkfifo");
        let upload_pack = format!("read _ < '{}'", fifo.display());
        Self::served_by(&upload_pack, Some(fifo), scratch)
    }

    /// An `origin` that writes what it was started with to `report`, then refuses the fetch.
    fn whose_origin_reports_to(report: &str) -> (Self, PathBuf) {
        let scratch = Scratch::new();
        let report_path = scratch.path().join(report);
        let upload_pack = format!(
            "{{ echo \"ssh=$GIT_SSH_COMMAND\"; echo \"pgid=$(ps -o pgid= -p $$ | tr -d ' ')\"; }} > '{}'\nexit 1",
            report_path.display()
        );
        (Self::served_by(&upload_pack, None, scratch), report_path)
    }
}

impl Drop for ARepository {
    fn drop(&mut self) {
        if let Some(fifo) = &self.release {
            // Opened read-write, so the open never waits for a reader that already left; closing
            // it hands a blocked reader its end of file.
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

fn reported(report: &Path, key: &str) -> String {
    let text = fs::read_to_string(report).expect("the upload-pack ran and reported");
    text.lines()
        .find_map(|line| line.strip_prefix(&format!("{key}=")))
        .unwrap_or_default()
        .to_string()
}

#[test]
fn a_fetch_from_a_remote_that_never_answers_is_killed_at_the_bound_and_says_so() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a checkout whose origin never answers, under a two-second bound
    with_the_bound();
    let repo = ARepository::whose_origin_never_answers();
    let checkout = repo.checkout.clone();

    // When it fetches its integration base
    let (fetched, took) = a_fetch_that_must_end(move || tddy_git::fetch_origin_master(&checkout));

    // Then the fetch fails at the bound, saying it was killed for not answering
    let refusal = fetched.expect_err("a fetch nobody answers must fail");
    assert!(
        refusal.contains("no answer within 2 s") && refusal.contains("killed"),
        "the refusal names the bound and the kill: {refusal}"
    );
    assert!(
        took >= THE_BOUND,
        "it waited the bound out first ({took:?})"
    );
}

#[test]
fn a_remote_git_child_runs_in_a_session_of_its_own() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a checkout whose origin reports the process group it was started in
    with_the_bound();
    let (repo, report) = ARepository::whose_origin_reports_to("started-with");
    let checkout = repo.checkout.clone();

    // When it fetches
    let _ = a_fetch_that_must_end(move || tddy_git::fetch_origin_master(&checkout));

    // Then git and what it starts are detached from this process's session and terminal
    let callers_group = unsafe { libc::getpgrp() }.to_string();
    let childs_group = reported(&report, "pgid");
    assert!(
        !childs_group.is_empty(),
        "the upload-pack reported its group"
    );
    assert_ne!(
        childs_group, callers_group,
        "a remote git child must not share the caller's process group (and so its terminal)"
    );
}

#[test]
fn an_unsettled_remote_git_runs_ssh_in_batch_mode() {
    // TODO(#bazel-rust-2 git-stub-remotes): moves to the stub
    let _host_git = tddy_workspace_bins::git_stub::host_git_until("git-stub-remotes");
    // Given a checkout with no settled agent and no configured ssh command
    with_the_bound();
    let (repo, report) = ARepository::whose_origin_reports_to("started-with");
    let checkout = repo.checkout.clone();

    // When it fetches through the ambient environment
    let _ = a_fetch_that_must_end(move || tddy_git::fetch_origin_master(&checkout));

    // Then ssh would have run in batch mode, unable to prompt
    let ssh = reported(&report, "ssh");
    assert!(
        ssh.contains("-o BatchMode=yes"),
        "GIT_SSH_COMMAND must carry batch mode on the ambient path, was {ssh:?}"
    );
}
