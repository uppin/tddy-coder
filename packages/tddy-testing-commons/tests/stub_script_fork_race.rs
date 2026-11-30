//! A stub script written by one test must be executable even while *other* threads of the same
//! test process fork.
//!
//! `fork` hands the child every descriptor the parent has open, and `O_CLOEXEC` only closes them at
//! `execve`. If a sibling thread forks while a stub's write fd is open, its child keeps a write
//! handle to the stub's inode until that child execs or exits. Linux then answers `execve` of the
//! stub with `ETXTBSY` ("Text file busy"). macOS does not, which is why the failure was only ever
//! seen on Linux (`sandboxed_cursor_cli_connect_session_returns_empty_livekit`, 6 passed / 1 failed).
//!
//! Renaming the script into place does not help: the inherited fd refers to the inode, not the
//! name. So the writer must never hold a write fd to the script in *this* process.
#![cfg(target_os = "linux")]

use std::io::Write as _;
use std::os::unix::fs::PermissionsExt as _;
use std::process::{Command, Stdio};
use std::sync::atomic::{AtomicBool, Ordering};
use std::sync::Arc;

use tddy_testing_commons::stub_scripts::a_stub_agent_script;

const ETXTBSY: i32 = 26;

/// Forks continuously; each child sits in the fork-to-exec window (holding every inherited fd)
/// for a few milliseconds, then `_exit`s. This is what a parallel test spawning an agent looks like
/// to the thread writing a stub.
struct HostileForkers {
    stop: Arc<AtomicBool>,
    threads: Vec<std::thread::JoinHandle<()>>,
}

fn hostile_forkers(count: usize) -> HostileForkers {
    let stop = Arc::new(AtomicBool::new(false));
    let threads = (0..count)
        .map(|_| {
            let stop = Arc::clone(&stop);
            std::thread::spawn(move || {
                while !stop.load(Ordering::Relaxed) {
                    // SAFETY: the child only calls async-signal-safe functions before `_exit`.
                    let pid = unsafe { libc::fork() };
                    if pid == 0 {
                        unsafe {
                            libc::usleep(3_000);
                            libc::_exit(0);
                        }
                    }
                    if pid > 0 {
                        let mut status = 0;
                        unsafe { libc::waitpid(pid, &mut status, 0) };
                    }
                }
            })
        })
        .collect();
    HostileForkers { stop, threads }
}

impl Drop for HostileForkers {
    fn drop(&mut self) {
        self.stop.store(true, Ordering::Relaxed);
        for t in self.threads.drain(..) {
            let _ = t.join();
        }
    }
}

fn exec_once(script: &std::path::Path) -> std::io::Result<std::process::ExitStatus> {
    Command::new(script)
        .stdin(Stdio::null())
        .stdout(Stdio::null())
        .stderr(Stdio::null())
        .status()
}

/// The mechanism, pinned deterministically: a write fd that a forked child inherited makes the
/// script unexecutable until that child is gone — even after the parent has closed its own copy.
#[test]
fn an_inherited_write_fd_makes_exec_fail_with_text_file_busy() {
    let dir = tempfile::tempdir().unwrap();
    let script = dir.path().join("stub.sh");
    let mut file = std::fs::File::create(&script).unwrap();
    file.write_all(b"#!/bin/sh\nexit 0\n").unwrap();
    std::fs::set_permissions(&script, std::fs::Permissions::from_mode(0o755)).unwrap();

    // SAFETY: the child only sleeps and `_exit`s.
    let child = unsafe { libc::fork() };
    if child == 0 {
        unsafe {
            libc::usleep(500_000);
            libc::_exit(0);
        }
    }
    drop(file);

    let err = exec_once(&script).expect_err("exec must fail while a child holds the write fd");
    assert_eq!(err.raw_os_error(), Some(ETXTBSY), "got {err}");

    let mut status = 0;
    unsafe { libc::waitpid(child, &mut status, 0) };
    exec_once(&script).expect("exec succeeds once the holder is gone");
}

/// The contract: a stub built by [`a_stub_agent_script`] execs on the first try while sibling
/// threads fork as fast as they can. Against `std::fs::write` this fails within a few dozen
/// iterations; any `ETXTBSY` at all is a failure — retrying would only hide the race.
#[test]
fn a_built_stub_execs_while_sibling_threads_fork() {
    let _forkers = hostile_forkers(8);
    let dir = tempfile::tempdir().unwrap();

    for i in 0..300 {
        let script = a_stub_agent_script(dir.path(), &format!("stub-{i}.sh"))
            .then_running("exit 0")
            .build();
        match exec_once(&script) {
            Ok(status) => assert!(status.success(), "iteration {i}: stub exited {status}"),
            Err(e) => panic!(
                "iteration {i}: exec of a freshly built stub failed: {e} \
                 (os error {:?}; {ETXTBSY} = ETXTBSY means a sibling fork inherited its write fd)",
                e.raw_os_error()
            ),
        }
    }
}
