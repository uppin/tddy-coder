//! An apply is all or nothing: a run that fails leaves no trace of the operations it had applied.
//!
//! A three-move plan once lost its language server after two moves, and left both in the tree. What
//! a failed run must put back is more than the files: git was told of the moves, the plan's anchors
//! were rewritten for the tree they left, and the journal says they happened — and while any of that
//! stands, the same plan cannot simply be applied again.
//!
//! Driven through the library's `apply` over the fake language server, with a test-binary move: the
//! engine authors that one without asking the server anything, so it is applied whatever the server
//! does when the next operation needs it.

mod harness;

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};
use std::time::{Duration, Instant};

use harness::{
    a_rename_in, a_workspace_whose_check_never_finishes_once_the_test_binary_has_moved,
    a_workspace_whose_test_binary_reads_a_file_beside_it,
    a_workspace_whose_test_binary_stands_alone, applying_over_a_fake_server, AFixtureWorkspace,
    CollectedSpawns, ORIGIN_LIB, THE_MOVED_TEST_BINARY, THE_TEST_BINARY,
};
use pretty_assertions::assert_eq;
use tddy_code_restructuring::api::RUN_UNDONE;
use tddy_code_restructuring::runner::RunSummary;
use tddy_code_restructuring::{console, Anchor, RefactorKind, RefactorOp, RestructureError};
use tddy_lsp::ProcessOutcome;
use tokio_util::sync::CancellationToken;

/// How long a test waits for a process a run is about to start before it stops the run anyway.
const LONG_ENOUGH_FOR_A_PROCESS_TO_START: Duration = Duration::from_secs(60);

fn moving_the_test_binary() -> RefactorOp {
    RefactorOp {
        op: RefactorKind::MoveTestBinaryToCrate,
        anchor: Anchor::Symbol {
            file: THE_TEST_BINARY.to_string(),
            path: "golden".to_string(),
        },
        name: None,
        to: Some("crates/destination".to_string()),
        ..a_rename_in(THE_TEST_BINARY, "golden", "unused")
    }
}

/// What a failed run must leave as it found it.
#[derive(Debug, PartialEq)]
struct Everything {
    /// Every file under `crates/`, with its bytes.
    files: BTreeMap<String, Vec<u8>>,
    /// Every directory under `crates/`.
    directories: Vec<String>,
    /// What git says of `crates/`: staged moves and added files included.
    git: Vec<String>,
    plan: Vec<u8>,
    /// The plan's journal and ledger, where it has them.
    state: BTreeMap<String, Vec<u8>>,
}

fn everything_in(workspace: &AFixtureWorkspace, plan: &Path) -> Everything {
    let root = workspace.path();
    let (mut files, mut directories) = (BTreeMap::new(), Vec::new());
    collect(root, &root.join("crates"), &mut files, &mut directories);
    let status = tddy_workspace_bins::git_stub::command()
        .args(["status", "--porcelain"])
        .current_dir(root)
        .output()
        .expect("git runs");
    let run = tddy_code_restructuring::state_directory_for_plan(root, plan).expect("a state path");
    Everything {
        files,
        directories,
        git: String::from_utf8_lossy(&status.stdout)
            .lines()
            .filter(|line| line.contains("crates/"))
            .map(str::to_string)
            .collect(),
        plan: std::fs::read(plan).expect("the plan reads"),
        state: ["journal.jsonl", "ledger.json"]
            .into_iter()
            .filter_map(|name| Some((name.to_string(), std::fs::read(run.join(name)).ok()?)))
            .collect(),
    }
}

fn collect(
    root: &Path,
    directory: &Path,
    files: &mut BTreeMap<String, Vec<u8>>,
    directories: &mut Vec<String>,
) {
    let mut entries: Vec<PathBuf> = std::fs::read_dir(directory)
        .expect("the directory reads")
        .map(|entry| entry.expect("an entry").path())
        .collect();
    entries.sort();
    for path in entries {
        let relative = path
            .strip_prefix(root)
            .expect("under the root")
            .display()
            .to_string();
        if path.is_dir() {
            directories.push(relative);
            collect(root, &path, files, directories);
        } else {
            files.insert(relative, std::fs::read(&path).expect("the file reads"));
        }
    }
}

/// Apply `plan` over the fake server started with `server`: the outcome, and the run's account.
async fn applying(
    workspace: &AFixtureWorkspace,
    plan: &Path,
    server: &[&str],
) -> (Result<RunSummary, String>, Vec<String>) {
    let account = Arc::new(Mutex::new(Vec::new()));
    let heard = Arc::clone(&account);
    let outcome = applying_over_a_fake_server(
        workspace,
        plan.to_path_buf(),
        server,
        CancellationToken::new(),
        move |options| {
            options.account = Arc::new(move |line: &str| {
                heard.lock().expect("the account").push(line.to_string());
            });
        },
    )
    .await;
    let account = account.lock().expect("the account").clone();
    (outcome, account)
}

#[tokio::test(flavor = "multi_thread")]
async fn a_server_lost_after_the_first_operation_leaves_no_trace_of_it() {
    // Given a plan that moves a test binary, then renames a function
    let workspace = a_workspace_whose_test_binary_stands_alone();
    let plan = workspace.a_plan_of(&[
        moving_the_test_binary(),
        a_rename_in(ORIGIN_LIB, "level", "tier"),
    ]);
    let before = everything_in(&workspace, &plan);

    // When it is applied over a server that dies as soon as the rename asks it something
    let (outcome, account) = applying(&workspace, &plan, &["--dies-on-outline"]).await;

    // Then the run fails, having applied the move and then undone it
    assert!(outcome.is_err(), "the run succeeded: {outcome:?}");
    let moved = console::operation(0, 0, 2, "MoveTestBinaryToCrate", 3, true);
    assert!(account.contains(&moved), "{account:?}");
    assert_eq!(account.last().map(String::as_str), Some(RUN_UNDONE));
    // And everything is as it was
    assert_eq!(everything_in(&workspace, &plan), before);
}

#[tokio::test(flavor = "multi_thread")]
async fn a_result_that_does_not_compile_is_undone_and_the_same_plan_applies_once_it_can() {
    // Given a move that leaves behind the file the binary reads
    let workspace = a_workspace_whose_test_binary_reads_a_file_beside_it();
    let plan = workspace.a_plan_of(&[moving_the_test_binary()]);
    let before = everything_in(&workspace, &plan);

    // When it is applied
    let (outcome, account) = applying(&workspace, &plan, &[]).await;

    // Then the compiler's refusal is returned and everything is as it was
    let refusal = outcome.expect_err("an apply whose result does not compile is a failed run");
    assert!(
        refusal.starts_with("1 of 1 operation(s) were applied, and the tree no longer compiles"),
        "{refusal}"
    );
    assert_eq!(account.last().map(String::as_str), Some(RUN_UNDONE));
    assert_eq!(everything_in(&workspace, &plan), before);

    // And once the file is where the moved binary looks for it, the same plan applies
    let expected = workspace
        .path()
        .join("crates/destination/tests/golden/expected.txt");
    std::fs::create_dir_all(expected.parent().expect("a parent")).expect("the directory");
    std::fs::write(expected, "2\n").expect("the file");
    let (outcome, _) = applying(&workspace, &plan, &[]).await;
    assert_eq!(
        outcome,
        Ok(RunSummary {
            applied: 1,
            total: 1,
            stopped_early: false,
        })
    );
    assert!(workspace.holds(THE_MOVED_TEST_BINARY));
}

#[tokio::test(flavor = "multi_thread")]
async fn a_run_stopped_during_its_last_check_is_undone() {
    // Given a move whose result is checked for ever
    let workspace = a_workspace_whose_check_never_finishes_once_the_test_binary_has_moved();
    let plan = workspace.a_plan_of(&[moving_the_test_binary()]);
    let before = everything_in(&workspace, &plan);

    // When its caller stops waiting once that check has started
    let (spawns, cancel) = (CollectedSpawns::default(), CancellationToken::new());
    let stopper = stopping_once_the_second_check_has_started(&spawns, &cancel);
    let recorder = spawns.recorder();
    let outcome =
        applying_over_a_fake_server(&workspace, plan.clone(), &[], cancel, move |options| {
            options.spawns = recorder
        })
        .await;
    stopper.join().expect("the stopper finishes");

    // Then the run says it was stopped, its check was killed, and everything is as it was
    assert_eq!(outcome, Err(RestructureError::CallerStopped.to_string()));
    let processes = spawns.processes();
    let checks = processes
        .iter()
        .filter(|(start, _)| start.program == "cargo");
    assert!(
        matches!(
            checks.last(),
            Some((_, Some(ProcessOutcome::Signalled { .. })))
        ),
        "{processes:?}"
    );
    assert_eq!(everything_in(&workspace, &plan), before);
}

/// Cancel `cancel` once `spawns` holds two `cargo`s: the check before the plan, and the one after.
fn stopping_once_the_second_check_has_started(
    spawns: &CollectedSpawns,
    cancel: &CancellationToken,
) -> std::thread::JoinHandle<()> {
    let (spawns, cancel) = (spawns.clone(), cancel.clone());
    std::thread::spawn(move || {
        let deadline = Instant::now() + LONG_ENOUGH_FOR_A_PROCESS_TO_START;
        let checks = || {
            let processes = spawns.processes();
            processes
                .iter()
                .filter(|(start, _)| start.program == "cargo")
                .count()
        };
        while checks() < 2 && Instant::now() < deadline {
            std::thread::sleep(Duration::from_millis(20));
        }
        cancel.cancel();
    })
}

#[tokio::test(flavor = "multi_thread")]
async fn a_resumed_run_that_fails_goes_back_to_where_it_resumed() {
    // Given a run that stopped, as it was told to, after its first operation
    let workspace = a_workspace_whose_test_binary_stands_alone();
    let plan = workspace.a_plan_of(&[
        moving_the_test_binary(),
        a_rename_in(ORIGIN_LIB, "level", "tier"),
    ]);
    let stopped = applying_over_a_fake_server(
        &workspace,
        plan.clone(),
        &[],
        CancellationToken::new(),
        |options| options.stop_after = Some(1),
    )
    .await
    .expect("the first operation applies");
    assert_eq!((stopped.applied, stopped.stopped_early), (1, true));
    let before = everything_in(&workspace, &plan);

    // When it is resumed over a server that dies on the second
    let outcome = applying_over_a_fake_server(
        &workspace,
        plan.clone(),
        &["--dies-on-outline"],
        CancellationToken::new(),
        |options| options.resume = true,
    )
    .await;

    // Then the first operation, which was not this run's, still stands
    assert!(outcome.is_err(), "the run succeeded: {outcome:?}");
    assert!(workspace.holds(THE_MOVED_TEST_BINARY));
    assert_eq!(everything_in(&workspace, &plan), before);
}
