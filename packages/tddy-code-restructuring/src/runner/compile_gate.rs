//! Whether the tree an `apply` starts from, and the one it leaves, compile.
//!
//! An operation the engine accepts can still leave source the compiler rejects: rust-analyzer's
//! "extract into function" copied early returns into functions of another return type, and plan 10
//! of the lifecycle destructure reported "applied 6 of 6" over seven `E0308`s. So an apply ends by
//! asking the compiler, over every package it touched, and a tree that does not compile is a failed
//! run.
//!
//! **`--all-targets`.** A move re-points imports that test targets use, and a moved test binary is
//! a test target: a check of the library alone passes over exactly the breakage these operations
//! cause, and CI then finds it. The cost is checking the touched packages' tests and dev
//! dependencies — `check`, not `build`, and only those packages.
//!
//! **The workspace's own build system.** A workspace with a `MODULE.bazel` is checked with
//! `bazel build //<package>:all` instead, and never with cargo ([`RustBuild`]).
//!
//! **Why a baseline.** Afterwards, a failure the plan caused and one that was already there look
//! the same. A fresh run therefore checks the packages the plan names first, and refuses to write
//! anything into a tree that does not compile — saying so, so it is not mistaken for the plan's
//! doing.
//!
//! **Cancellable.** A check of a few packages' test targets takes minutes on a cold cache, and the
//! run's cancellation token is how its caller says it has stopped waiting — so the check is polled
//! against that token and killed when it fires, rather than left to run out on its own.

use std::collections::BTreeSet;
use std::io::Read;
use std::path::{Path, PathBuf};
use std::process::{Command, ExitStatus, Stdio};
use std::thread::JoinHandle;
use std::time::{Duration, Instant};

use tokio_util::sync::CancellationToken;

use crate::apply::touched_paths;
use crate::backends::rust::{human_delta, ProgressSink};
use crate::bazel::Bazel;
use crate::crate_move::{declared_package_name, normalized, Destination};
use crate::journal::Journal;
use crate::plan::RefactorKind;
use crate::spawn_record::{purpose, RecordedChild, SpawnRecorder};
use crate::{Plan, RestructureError, Result, RustBuild, TouchedPackage};

use super::bazel_check;
use super::tidy::diagnostics::{errors_of, parse, Diagnostic};
use super::tidy::{tidy, Tidied, Tidying};
use super::{Options, StatePaths};

/// The packages a fresh apply's baseline check covers: those owning every file the plan
/// names (its snapshot and its anchors), and the destination crate of each cross-crate move.
///
/// A destination counts because a move writes into it, so a failure already there would otherwise
/// surface after the apply and be blamed on the plan. A `to` with no manifest adds nothing and
/// raises nothing here — that is a crate the move creates, and there is nothing to check before it
/// exists. A manifest that is there but cannot be read, or declares no package, is refused.
pub(super) fn baseline_packages(
    fs: &dyn tddy_fs::Fs,
    root: &Path,
    plan: &Plan,
) -> Result<BTreeSet<TouchedPackage>> {
    let named = plan
        .snapshot
        .keys()
        .cloned()
        .chain(plan.ops.iter().map(|op| op.anchor.file().to_string()));
    let mut packages = owning_packages(fs, root, named)?;
    let destinations = plan
        .ops
        .iter()
        .filter(|op| op.op.moves_across_crates() || op.op == RefactorKind::MoveTestBinaryToCrate)
        .filter_map(|op| op.to.as_deref());
    for to in destinations {
        packages.extend(destination_package(fs, root, to)?);
    }
    Ok(packages)
}

/// The package `to`'s manifest declares, `None` when `to` has no manifest yet.
///
/// Only a missing manifest is passed over: one that cannot be read or declares no `[package] name`
/// is [`Destination::read`]'s refusal, not a destination to leave out of the baseline.
fn destination_package(
    fs: &dyn tddy_fs::Fs,
    root: &Path,
    to: &str,
) -> Result<Option<TouchedPackage>> {
    match fs.metadata_follow(&root.join(to).join("Cargo.toml")) {
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(None),
        _ => Destination::read_on(fs, root, to).map(|destination| {
            Some(TouchedPackage {
                name: destination.package,
                directory: PathBuf::from(normalized(to)),
            })
        }),
    }
}

/// Refuse a fresh, writing run whose tree does not compile before the plan touches it.
///
/// Checked over [`baseline_packages`]: the packages owning every file the plan names, and every
/// cross-crate move's destination — the packages whose failure afterwards would otherwise be
/// blamed on it.
///
/// Skipped for a dry run, which writes nothing, and for a run continuing a journal (`--resume`,
/// `--from`): that tree already holds the earlier run's edits, so a baseline would judge the plan's
/// own partial work, and [`refuse_a_broken_result`] checks everything the journal records anyway —
/// the same line [`super::open_run`] draws for the snapshot.
pub fn refuse_a_broken_baseline(
    root: &Path,
    plan: &Plan,
    options: &Options,
    cancel: &CancellationToken,
) -> Result<()> {
    if options.dry_run || options.continues_a_journal() {
        return Ok(());
    }
    let packages = baseline_packages(&*options.fs, root, plan)?;

    match failing_check(&Checking::of(root, options, cancel), &packages)? {
        None => Ok(()),
        Some(Rejection {
            checked, errors, ..
        }) => Err(RestructureError::BaselineDoesNotCompile { checked, errors }),
    }
}

/// Fail a writing run whose tree does not compile after its operations.
///
/// Over the packages owning every file the journal records a completed edit to — this run's and,
/// for a resumed run, the earlier ones' — since those are the edits the tree now holds. The edits
/// stay applied: the error says how to roll them back.
///
/// A check cancelled here leaves the same edits behind, uncompiled, so the run's progress sink is
/// told so before the cancellation is returned — the cancellation alone would read as though
/// nothing had happened.
pub fn refuse_a_broken_result(
    root: &Path,
    options: &Options,
    run: AppliedRun<'_>,
    cancel: &CancellationToken,
) -> Result<()> {
    let AppliedRun {
        journal,
        paths,
        applied,
        total,
    } = run;
    if options.dry_run || applied == 0 {
        return Ok(());
    }
    let touched = completed_edit_paths(journal);
    let packages = owning_packages(&*options.fs, root, touched.iter().cloned())?;

    let checked = failing_check(&Checking::of(root, options, cancel), &packages);
    if matches!(checked, Err(RestructureError::CallerStopped)) {
        (options.progress)(&format!(
            "compile check cancelled: {applied} of {total} operation(s) are on disk and in the \
             journal, and were not checked to compile"
        ));
    }
    let broken = match checked? {
        None => tidy_a_complete_run(root, options, (applied, total), &touched, &packages, cancel)?,
        Some(rejection) => Some(untidied(rejection, &touched)),
    };
    match broken {
        None => Ok(()),
        Some((checked, errors)) => Err(RestructureError::AppliedTreeDoesNotCompile {
            applied,
            total,
            checked,
            touched: touched.into_iter().collect::<Vec<_>>().join(", "),
            journal: paths
                .journal
                .parent()
                .unwrap_or(&paths.journal)
                .display()
                .to_string(),
            errors,
        }),
    }
}

/// The check and errors of a failed result check, led by what it says about the tidy it kept from
/// running.
fn untidied(rejection: Rejection, touched: &BTreeSet<String>) -> (String, String) {
    let note = untidied_note(&rejection.said, touched);
    (rejection.checked, format!("{note}{}", rejection.errors))
}

/// What a failed result check says about the tidy it kept from running: that the written files were
/// neither tidied nor formatted, and how many `unused import` warnings the failing check reported in
/// them (`said` is the check's `short` lines, `touched` the files the run wrote). One line ending
/// in a newline, written ahead of the compiler's errors.
fn untidied_note(said: &str, touched: &BTreeSet<String>) -> String {
    let left = said
        .lines()
        .filter(|line| {
            let Some((place, warning)) = line.split_once(": warning: ") else {
                return false;
            };
            let file = place.rsplitn(3, ':').nth(2).unwrap_or(place);
            warning.starts_with("unused import") && touched.iter().any(|path| file.ends_with(path))
        })
        .count();
    format!(
        "the tidy did not run, so the written files were neither tidied nor formatted; the failing \
         check reported {left} `unused import` warning(s) in them\n"
    )
}

/// Tidy the tree of a run that applied **every** operation, returning the check and errors when
/// the tidied tree no longer compiles.
///
/// Only a complete run: tidying rewrites files, and a later operation's anchors are read against
/// the tree the earlier ones left, so a run stopped early (`--stop-after`) must leave its files
/// exactly as the operations wrote them.
fn tidy_a_complete_run(
    root: &Path,
    options: &Options,
    (applied, total): (usize, usize),
    touched: &BTreeSet<String>,
    packages: &BTreeSet<TouchedPackage>,
    cancel: &CancellationToken,
) -> Result<Option<(String, String)>> {
    if applied != total {
        return Ok(None);
    }
    let tidying = Tidying {
        root,
        fs: &*options.fs,
        packages,
        touched,
        progress: &options.progress,
        cancel,
        spawns: &options.spawns,
        bazel: &options.bazel,
    };
    match tidy(&tidying)? {
        Tidied::Compiles => Ok(None),
        Tidied::Broken { checked, errors } => Ok(Some((checked, errors))),
    }
}

/// Every file a completed edit in the journal touched.
pub(super) fn completed_edit_paths(journal: &Journal) -> BTreeSet<String> {
    journal
        .completed()
        .filter_map(|record| record.edit.as_ref())
        .flat_map(touched_paths)
        .collect()
}

/// What a writing run leaves for [`refuse_a_broken_result`] to judge: the journal of its edits,
/// where that journal lives, and how far through the plan it got.
pub struct AppliedRun<'a> {
    pub journal: &'a Journal,
    pub paths: &'a StatePaths,
    /// Operations applied, this run's and any earlier run's it continued.
    pub applied: usize,
    /// Operations in the plan.
    pub total: usize,
}

/// The package of the nearest manifest above each file, within `root`: its `[package] name` and the
/// directory, relative to `root`, that the manifest is in.
///
/// Walked from the file's directory rather than read from `cargo metadata`, because a file a move
/// just renamed away no longer exists — its directory usually still does, and a manifest above it
/// certainly does. A file no package owns is compiled by nothing, so it adds nothing to check.
pub(super) fn owning_packages(
    fs: &dyn tddy_fs::Fs,
    root: &Path,
    files: impl Iterator<Item = String>,
) -> Result<BTreeSet<TouchedPackage>> {
    let mut packages = BTreeSet::new();
    for file in files {
        let mut directory = root.join(&file);
        while directory.pop() && directory.starts_with(root) {
            let manifest = directory.join("Cargo.toml");
            if fs
                .metadata_follow(&manifest)
                .map(|m| m.kind != tddy_fs::FsKind::File)
                .unwrap_or(true)
            {
                continue;
            }
            if let Some(name) = declared_package_name(&fs.read_to_string(&manifest)?) {
                packages.insert(TouchedPackage {
                    name: name.to_string(),
                    directory: directory
                        .strip_prefix(root)
                        .unwrap_or(&directory)
                        .to_path_buf(),
                });
                break;
            }
        }
    }
    Ok(packages)
}

/// What the checks of one run are run with.
pub(super) struct Checking<'a> {
    pub root: &'a Path,
    /// The filesystem port the workspace and a check's diagnostics are read through.
    pub fs: &'a dyn tddy_fs::Fs,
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
pub(super) fn failing_check(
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

/// Why a check failed: the check as a reader runs it, the compiler's errors, and everything the
/// compiler said in its `short` lines — which also carries its warnings.
pub(super) struct Rejection {
    pub(super) checked: String,
    pub(super) errors: String,
    pub(super) said: String,
}

/// What a caller reads from a check.
#[derive(Clone, Copy, PartialEq, Eq)]
pub(super) enum Wanted {
    /// Whether the tree compiles, and why it does not.
    Verdict,
    /// Every diagnostic as well, warnings included, typed.
    Diagnostics,
}

/// What a finished check said.
pub(super) struct CheckOutput {
    /// The check as a refusal names it.
    pub checked: String,
    pub succeeded: bool,
    /// The compiler's diagnostics. Empty from a check asked only for its verdict that passed, and
    /// from a `cargo check` asked only for its verdict.
    pub diagnostics: Vec<Diagnostic>,
    /// Why the check failed, in the compiler's lines. Empty from a check that passed.
    pub errors: String,
    /// What the check said, its warnings in the compiler's `short` form.
    pub said: String,
}

/// Compile every target of `packages` with the workspace's build system and wait for it, killing it
/// when the run is cancelled ([`RestructureError::CallerStopped`]).
///
/// What the baseline, the result check and the tidy share: one way to choose and spawn the build,
/// drain its pipes and honour the run's cancellation.
pub(super) fn run_check(
    checking: &Checking<'_>,
    packages: &BTreeSet<TouchedPackage>,
    wanted: Wanted,
) -> Result<CheckOutput> {
    match RustBuild::of_workspace(checking.fs, checking.root, packages)? {
        RustBuild::Cargo => cargo_check(checking, packages, wanted),
        RustBuild::Bazel => bazel_check::check(checking, packages, wanted),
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
        .spawn(purpose::COMPILE_GATE, &mut command)?;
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
            // The compiler's own children are not killed with it: cargo's `rustc` finishes the
            // unit it is compiling, and Bazel's server stops the build its client left.
            child.kill()?;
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

    /// A workspace holding only the `origin` crate, with a test binary a plan can name.
    fn a_workspace_with_only_the_origin_crate() -> tempfile::TempDir {
        let workspace = tempfile::tempdir().expect("a temporary workspace");
        let root = workspace.path();
        std::fs::create_dir_all(root.join("crates/origin/tests")).expect("tests");
        std::fs::write(
            root.join("crates/origin/Cargo.toml"),
            "[package]\nname = \"origin\"\nversion = \"0.1.0\"\n",
        )
        .expect("the manifest");
        std::fs::write(
            root.join("crates/origin/tests/golden.rs"),
            "#[test]\nfn t() {}\n",
        )
        .expect("the test binary");
        workspace
    }

    fn a_package(name: &str) -> TouchedPackage {
        TouchedPackage {
            name: name.to_string(),
            directory: PathBuf::from("crates").join(name),
        }
    }

    /// `#reshape` 9/19: a destination a move will create has no manifest yet, and so nothing to
    /// check before the move — it adds no package and raises nothing.
    #[test]
    fn a_destination_without_a_manifest_adds_no_package_to_the_baseline() {
        // Given a test-binary move to a crate directory that does not exist yet
        let workspace = a_workspace_with_only_the_origin_crate();
        let plan = Plan::parse(
            "{\"v\":1,\"snapshot\":{}}\n\
             {\"op\":\"move_test_binary_to_crate\",\"anchor\":{\"kind\":\"symbol\",\
             \"file\":\"crates/origin/tests/golden.rs\",\"path\":\"golden\"},\
             \"to\":\"crates/not-yet\"}\n",
        )
        .expect("the plan parses");

        // When the baseline's packages are read
        let packages = baseline_packages(&tddy_fs::DiskFs, workspace.path(), &plan)
            .expect("the packages are read");

        // Then only the origin is checked, named with the directory its manifest is in
        assert_eq!(packages, BTreeSet::from([a_package("origin")]));
    }

    /// A destination that exists but whose manifest names no package is not a crate the move
    /// creates, so the baseline does not quietly leave it out.
    #[test]
    fn a_destination_whose_manifest_declares_no_package_is_refused() {
        // Given a test-binary move to a directory whose manifest declares no `[package] name`
        let workspace = a_workspace_with_only_the_origin_crate();
        std::fs::create_dir_all(workspace.path().join("crates/destination")).expect("the dir");
        std::fs::write(
            workspace.path().join("crates/destination/Cargo.toml"),
            "[workspace]\nmembers = []\n",
        )
        .expect("the manifest");
        let plan = Plan::parse(
            "{\"v\":1,\"snapshot\":{}}\n\
             {\"op\":\"move_test_binary_to_crate\",\"anchor\":{\"kind\":\"symbol\",\
             \"file\":\"crates/origin/tests/golden.rs\",\"path\":\"golden\"},\
             \"to\":\"crates/destination\"}\n",
        )
        .expect("the plan parses");

        // When the baseline's packages are read
        let refusal = baseline_packages(&tddy_fs::DiskFs, workspace.path(), &plan)
            .expect_err("a manifest naming no package is refused");

        // Then the refusal says the manifest declares no package
        assert!(
            refusal.to_string().contains("declares no `[package] name`"),
            "{refusal}"
        );
    }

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
    fn checks_every_target_of_each_package_without_colour() {
        // Given two packages to check
        let packages = BTreeSet::from([a_package("origin"), a_package("destination")]);

        // When the check's arguments are written
        let arguments = RustBuild::Cargo
            .check_command(&packages, "short")
            .arguments;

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
}
