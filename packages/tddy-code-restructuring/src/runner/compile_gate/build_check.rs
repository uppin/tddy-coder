//! How a compile check of the touched packages is run: with cargo or with the workspace's Bazel
//! ([`RustBuild`]), killed when the run is cancelled, its diagnostics read for whoever asked.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::Path;
use std::process::{Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use crate::backends::rust::{human_delta, ProgressSink};
use crate::bazel::Bazel;
use crate::runner::tidy::diagnostics::{errors_of, parse, Diagnostic};
use crate::runner::Options;
use crate::spawn_record::{purpose, RecordedChild, SpawnRecorder};
use crate::{RestructureError, Result, RustBuild, TouchedPackage};

mod bazel;

/// What the checks of one run are run with.
pub(in crate::runner) struct Checking<'a> {
    pub root: &'a Path,
    /// The filesystem port the workspace and a check's diagnostics are read through.
    pub fs: &'a dyn tddy_fs_contract::Fs,
    /// The Bazel a Bazel workspace is checked with.
    pub bazel: &'a Bazel,
    /// Where the processes a check starts are recorded.
    pub spawns: &'a SpawnRecorder,
    /// The run's cancellation: a check is killed when it fires.
    pub cancel: &'a CancellationToken,
    /// Where a check that does not finish says what it is waiting for, every `wait_heartbeat`.
    pub progress: &'a ProgressSink,
    pub wait_heartbeat: Duration,
}

impl<'a> Checking<'a> {
    /// The checks of the run `options` describes, over the tree at `root`.
    pub fn of(root: &'a Path, options: &'a Options, cancel: &'a CancellationToken) -> Self {
        Self {
            root,
            fs: &*options.fs,
            bazel: &options.bazel,
            spawns: &options.spawns,
            cancel,
            progress: &options.progress,
            wait_heartbeat: options.wait_heartbeat,
        }
    }
}

/// How often a running check is asked whether it has finished, and the token whether to stop it.
const CANCEL_CHECK: Duration = Duration::from_millis(100);

/// Compile every target of `packages`, and return the command and the compiler's errors when that
/// fails. Nothing to check is nothing failing.
///
/// Returns [`RestructureError::CallerStopped`] when `cancel` fires first, after killing the check:
/// nothing about the tree is known then, so it is neither a pass nor a failure.
pub(in crate::runner) fn failing_check(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
) -> Result<Option<Rejection>> {
    if packages.is_empty() {
        return Ok(None);
    }
    let output = run_check(checking, packages, Wanted::Verdict)?;
    if output.succeeded {
        return Ok(None);
    }
    Ok(Some(Rejection {
        checked: output.checked,
        errors: output.errors,
        said: output.said,
    }))
}

/// Name, on `account`, each file of `written` that the check of `packages` did not compile.
///
/// cargo compiles every target a package has; Bazel only those its build files declare, so a test a
/// build file leaves out passes a check that never read it. Nothing is said in a cargo workspace.
pub(in crate::runner) fn name_what_was_not_compiled(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
    written: &BTreeSet<String>,
    account: &ProgressSink,
) -> Result<()> {
    if packages.is_empty()
        || RustBuild::of_workspace(checking.fs, checking.root, packages)? == RustBuild::Cargo
    {
        return Ok(());
    }
    // A file a move renamed away is no longer there to be compiled.
    let sources: Vec<String> = written
        .iter()
        .filter(|file| file.ends_with(".rs") && checking.fs.exists(&checking.root.join(file)))
        .cloned()
        .collect();
    if sources.is_empty() {
        return Ok(());
    }
    for file in bazel::not_built(checking, packages, &sources)? {
        account(&format!(
            "not checked: `{file}` is a source of no Bazel target, so `bazel build` did not compile \
             it"
        ));
    }
    Ok(())
}

/// Why a check failed: the check as a reader runs it, the compiler's errors, and everything the
/// compiler said in its `short` lines — which also carries its warnings.
pub(in crate::runner) struct Rejection {
    pub(in crate::runner) checked: String,
    pub(in crate::runner) errors: String,
    pub(in crate::runner) said: String,
}

/// What a caller reads from a check.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(in crate::runner) enum Wanted {
    /// Whether the tree compiles, and why it does not.
    Verdict,
    /// Every diagnostic as well, warnings included, typed.
    Diagnostics,
}

/// What a finished check said.
pub(in crate::runner) struct CheckOutput {
    /// The check as a refusal names it.
    pub(in crate::runner) checked: String,
    pub(in crate::runner) succeeded: bool,
    /// The compiler's diagnostics. Empty from a check asked only for its verdict that passed, and
    /// from a `cargo check` asked only for its verdict.
    pub(in crate::runner) diagnostics: Vec<Diagnostic>,
    /// Why the check failed, in the compiler's lines. Empty from a check that passed.
    pub(in crate::runner) errors: String,
    /// What the check said, its warnings in the compiler's `short` form.
    pub(in crate::runner) said: String,
}

/// Compile every target of `packages` with the workspace's build system and wait for it, killing it
/// when the run is cancelled ([`RestructureError::CallerStopped`]).
///
/// What the baseline, the result check and the tidy share: one way to choose and spawn the build,
/// drain its pipes and honour the run's cancellation.
pub(in crate::runner) fn run_check(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
    wanted: Wanted,
) -> Result<CheckOutput> {
    match RustBuild::of_workspace(checking.fs, checking.root, packages)? {
        RustBuild::Cargo => cargo_check(checking, packages, wanted),
        RustBuild::Bazel => bazel::check(checking, packages, wanted),
    }
}

/// `cargo check --all-targets` over `packages`, in `short` lines for a verdict and in `json` for the
/// diagnostics. Never in colour: the gate and the tidy read what cargo writes — warnings counted,
/// errors picked out — and a caller's `CARGO_TERM_COLOR=always` would wrap those words in escape
/// codes no reader here matches.
fn cargo_check(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
    wanted: Wanted,
) -> Result<CheckOutput> {
    let format = match wanted {
        Wanted::Verdict => "short",
        Wanted::Diagnostics => "json",
    };
    let check = RustBuild::Cargo.check_command(packages, format);
    let checked = RustBuild::Cargo.described_check(packages);
    let mut command = checking.spawns.command(&check.program);
    command.args(&check.arguments).current_dir(checking.root);
    let finished = run_to_end(
        checking,
        command,
        &checked,
        "the run cannot see cargo's own children",
    )?;
    let diagnostics = parse(&finished.stdout);
    let errors = match (finished.status.success(), wanted) {
        (true, _) => String::new(),
        (false, Wanted::Verdict) => compiler_errors(&finished.stderr),
        (false, Wanted::Diagnostics) => {
            errors_of(&diagnostics).unwrap_or_else(|| compiler_errors(&finished.stderr))
        }
    };
    Ok(CheckOutput {
        checked,
        succeeded: finished.status.success(),
        diagnostics,
        errors,
        said: finished.stderr,
    })
}

/// How a process ended, and what it wrote.
pub(super) struct Finished {
    pub status: ExitStatus,
    pub stdout: String,
    pub stderr: String,
}

/// Run `command` to its end, draining both pipes and killing it when the run is cancelled.
/// `waiting_on` and `blind` are what a heartbeat says while it lasts: the command, and what of it
/// the run cannot see.
pub(super) fn run_to_end(
    checking: &Checking<'_>,
    mut command: Command,
    waiting_on: &str,
    blind: &str,
) -> Result<Finished> {
    command
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped());
    let mut child = checking
        .spawns
        .spawn_group(purpose::COMPILE_GATE, &mut command)?;
    // Both pipes are drained on threads of their own while the check runs: a check that fails
    // writes more than a pipe holds, and a compiler blocked writing would never exit for
    // `try_wait` to see.
    let stdout = drain(child.take_stdout());
    let stderr = drain(child.take_stderr());
    let status = exit_or_kill(&mut child, checking, waiting_on, blind)?;
    Ok(Finished {
        status,
        stdout: stdout.join().unwrap_or_default(),
        stderr: stderr.join().unwrap_or_default(),
    })
}

/// The status `child` exits with, or [`RestructureError::CallerStopped`] once the run is cancelled
/// first and the child has been killed.
///
/// A check of a few packages' test targets takes minutes on a cold cache, and one blocked on a
/// build script never finishes at all; the run says which check it is waiting on, and its pid, on
/// the run's own heartbeat. The pid is the only child this repository can name.
fn exit_or_kill(
    child: &mut RecordedChild,
    checking: &Checking<'_>,
    waiting_on: &str,
    blind: &str,
) -> Result<ExitStatus> {
    let started = Instant::now();
    let mut last_beat = started;
    loop {
        if let Some(status) = child.try_wait()? {
            return Ok(status);
        }
        if checking.cancel.is_cancelled() {
            // The whole group: `bazel` is often a launcher that waits for the real client, and
            // killing it alone leaves that client building. Bazel's server is in a session of its
            // own, and stops the build its client left.
            child.kill_group()?;
            child.wait()?;
            return Err(RestructureError::CallerStopped);
        }
        let now = Instant::now();
        if now.duration_since(last_beat) >= checking.wait_heartbeat {
            last_beat = now;
            (checking.progress)(&format!(
                "still waiting ({}) — {waiting_on} (pid {}); {blind}",
                human_delta(started.elapsed()),
                child.id()
            ));
        }
        std::thread::sleep(CANCEL_CHECK);
    }
}

/// Everything a child's pipe carries, read to the end on a thread of its own.
fn drain<R: Read + Send + 'static>(mut pipe: Option<R>) -> JoinHandle<String> {
    std::thread::spawn(move || {
        let mut bytes = Vec::new();
        if let Some(pipe) = pipe.as_mut() {
            // A read that fails part-way still leaves what was read, which is the evidence
            // there is.
            let _ = pipe.read_to_end(&mut bytes);
        }
        String::from_utf8_lossy(&bytes).into_owned()
    })
}

/// The lines of a failed check that report an error: cargo's own `error: …` and, in the short
/// message format, the compiler's `path:line:col: error[E…]: …` / `path:line:col: error: …`.
///
/// Not every line mentioning the word: a warning about `error_handling.rs`, or a note quoting an
/// `Error` type, is not an error, and the whole point of the list is which lines are.
pub(super) fn compiler_errors(said: &str) -> String {
    let errors: Vec<&str> = said
        .lines()
        .filter(|line| line.starts_with("error") || line.contains(": error"))
        .collect();
    // Every line cargo wrote when none names an error: a failure it did not word as one is still
    // a failure, and its whole account is the only evidence there is.
    if errors.is_empty() {
        said.trim().to_string()
    } else {
        errors.join("\n")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

    #[test]
    fn keeps_the_error_lines_of_a_failed_check_and_drops_the_ones_merely_mentioning_the_word() {
        // Given a failed check's stderr, with a warning and a note that mention "error"
        let said = "\
warning: unused import in src/error_handling.rs
src/lib.rs:3:5: error[E0308]: mismatched types
src/lib.rs:9:1: error: cannot find macro `nope` in this scope
note: expected `Result<(), Error>`
error: could not compile `demo` (lib) due to 2 previous errors";

        // When its errors are picked out
        let errors = compiler_errors(said);

        // Then exactly the three error lines remain, in order
        assert_eq!(
            errors,
            "src/lib.rs:3:5: error[E0308]: mismatched types\n\
             src/lib.rs:9:1: error: cannot find macro `nope` in this scope\n\
             error: could not compile `demo` (lib) due to 2 previous errors"
        );
    }

    #[test]
    fn keeps_everything_cargo_said_when_no_line_names_an_error() {
        // Given a failed check whose stderr words nothing as an error
        let said = "  Blocking waiting for file lock\nfailed to spawn rustc  \n";

        // When its errors are picked out
        let errors = compiler_errors(said);

        // Then its whole account is kept, trimmed
        assert_eq!(
            errors,
            "Blocking waiting for file lock\nfailed to spawn rustc"
        );
    }

    #[test]
    fn checks_every_target_of_each_package_without_colour() {
        // Given two packages to check
        let packages = BTreeSet::from(["origin", "destination"].map(|name| TouchedPackage {
            name: name.to_string(),
            directory: PathBuf::from("crates").join(name),
        }));

        // When the check's arguments are written
        let arguments = RustBuild::Cargo.check_command(&packages, "short").arguments;

        // Then colour is off whatever the caller's environment asks for, and each package is named
        assert_eq!(
            arguments,
            [
                "check",
                "--all-targets",
                "--message-format",
                "short",
                "--color",
                "never",
                "-p",
                "destination",
                "-p",
                "origin",
            ]
        );
    }
}
