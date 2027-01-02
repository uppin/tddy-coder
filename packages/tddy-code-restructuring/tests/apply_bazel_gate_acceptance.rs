//! In a workspace that builds its Rust with Bazel, an apply is judged by Bazel, and cargo is never run.
//!
//! The Bazel here is a stand-in: a script that answers `build`, `aquery` and `info` the way Bazel does,
//! "compiling" by looking at the tree. So what is driven is this crate's side of the check — which
//! targets it asks for, how it reads rustc's diagnostics from a failed build and from the files a
//! passing one leaves, and what it does with them. The workspace is otherwise the compile gate's own
//! (`apply_compile_gate_acceptance.rs`), moving a test binary, which asks no language server anything.

mod harness;

use std::io::Write;
use std::path::Path;
use std::process::{Command, Stdio};

use harness::{
    a_workspace_whose_test_binary_stands_alone, applying_checked_by,
    moving_the_test_binary_checked_by, AFixtureWorkspace, CollectedSpawns, THE_TEST_BINARY,
};
use std::sync::Arc;
use std::time::Duration;

use tddy_code_restructuring::bazel::project::BazelProject;
use tddy_code_restructuring::bazel::Bazel;
use tddy_code_restructuring::runner::RunSummary;
use tddy_code_restructuring::{
    client_capabilities, server_settings, Anchor, Position, RefactorKind, RefactorOp,
};
use tddy_lsp::{LanguageId, LaunchSpec, LspAllowList, LspKey, LspRegistry, RootSettings};
use tddy_task_contract::MemTasks;

const THE_MOVED_TEST_BINARY: &str = "crates/destination/tests/golden.rs";

/// A test binary with one import nothing reads.
const A_TEST_WITH_AN_UNUSED_IMPORT: &str = "//! Needs nothing but itself.
use std::collections::HashMap;

#[test]
fn doubles() {
    assert_eq!(1 + 1, 2);
}
";

/// What a failed build passes on to Bazel's stderr: Bazel's own lines around rustc's json.
const A_FAILED_BUILD: &str = r#"ERROR: crates/origin/BUILD.bazel:1:16: Compiling Rust rlib origin failed: (Exit 1)
{"$message_type":"diagnostic","message":"mismatched types","code":{"code":"E0308"},"level":"error","spans":[{"file_name":"crates/origin/src/lib.rs","byte_start":30,"byte_end":35,"line_start":2,"column_start":5,"is_primary":true}],"children":[]}
{"$message_type":"diagnostic","message":"aborting due to 1 previous error","code":null,"level":"error","spans":[],"children":[]}
ERROR: Build did NOT complete successfully
"#;

/// The stand-in. It runs in the workspace root; what it is to say is in the files beside it.
const STAND_IN: &str = r#"#!/bin/sh
here=$(dirname "$0")
shift
case "$1" in
  build)
    if [ -f "$here/broken" ]; then cat "$here/broken" >&2; exit 1; fi
    if [ -f "$here/broken-once-moved" ] && [ -f crates/destination/tests/golden.rs ]; then
      cat "$here/broken-once-moved" >&2; exit 1
    fi
    : > "$here/golden.rustc-output"
    if grep -q "^use std::collections::HashMap;" crates/*/tests/golden.rs; then
      cp "$here/unused-import" "$here/golden.rustc-output"
    fi
    ;;
  aquery) cat "$here/action-graph.json" ;;
  query)
    # The sources of the targets: every Rust file of the two crates but those the stand-in leaves out.
    for file in $(find crates -name '*.rs'); do
      grep -qx "$file" "$here/unlisted" 2>/dev/null && continue
      echo "//$(echo "$file" | cut -d/ -f1,2):$(echo "$file" | cut -d/ -f3-)"
    done
    ;;
  run)
    # The project generator: what each package's build file says, as one string.
    built=$(cat crates/*/BUILD.bazel | tr -d '\n' | sed 's/"/\\"/g')
    echo "{\"kind\":\"finished\",\"project\":{\"crates\":[],\"built\":\"$built\"}}"
    ;;
  info) echo "$here" ;;
  *) echo "unexpected: $*" >&2; exit 2 ;;
esac
"#;

/// The one compile the stand-in's action query reports: the moved test binary's, writing
/// `golden.rustc-output` under the execution root.
const ACTION_GRAPH: &str = r#"{
  "artifacts": [{"id": 1, "pathFragmentId": 1}],
  "pathFragments": [{"id": 1, "label": "golden.rustc-output"}],
  "actions": [{
    "arguments": ["process_wrapper", "--", "rustc", "crates/destination/tests/golden.rs"],
    "outputIds": [1]
  }]
}"#;

/// `fixture` made a Bazel workspace whose packages are the two crates.
fn a_bazel_workspace(fixture: AFixtureWorkspace) -> AFixtureWorkspace {
    fixture.rewriting("MODULE.bazel", "bazel_dep(name = \"rules_rust\")\n");
    for package in ["origin", "destination"] {
        fixture.rewriting(
            &format!("crates/{package}/BUILD.bazel"),
            &format!("tddy_rust_crate(\n    name = \"{package}\",\n)\n"),
        );
    }
    fixture
}

/// The stand-in Bazel, installed in `directory` beside `said`: the files it answers from.
fn a_stand_in_bazel(directory: &Path, said: &[(&str, &str)]) -> Bazel {
    for (name, content) in said {
        std::fs::write(directory.join(name), content).expect("what the stand-in says");
    }
    std::fs::write(directory.join("action-graph.json"), ACTION_GRAPH).expect("the action graph");
    let script = directory.join("bazel");
    // Written by a child process, so no other test's fork inherits an open write descriptor of a file
    // this one is about to execute.
    let mut writer = Command::new("sh")
        .args(["-c", "cat > \"$1\" && chmod +x \"$1\"", "sh"])
        .arg(&script)
        .stdin(Stdio::piped())
        .spawn()
        .expect("sh runs");
    writer
        .stdin
        .take()
        .expect("stdin is piped")
        .write_all(STAND_IN.as_bytes())
        .expect("the script is piped");
    assert!(writer.wait().expect("sh ends").success());
    Bazel::at(script)
}

/// rustc's `unused_imports` warning over the `use` line of [`A_TEST_WITH_AN_UNUSED_IMPORT`], with the
/// removal it suggests.
fn the_unused_import_warning() -> String {
    let start = A_TEST_WITH_AN_UNUSED_IMPORT
        .find("use std")
        .expect("the use line");
    let end = start + "use std::collections::HashMap;\n".len();
    let name = start + "use ".len();
    format!(
        "{{\"$message_type\":\"diagnostic\",\"message\":\"unused import: `std::collections::HashMap`\",\
         \"code\":{{\"code\":\"unused_imports\"}},\"level\":\"warning\",\"spans\":[{{\
         \"file_name\":\"{THE_MOVED_TEST_BINARY}\",\"byte_start\":{name},\"byte_end\":{},\
         \"line_start\":2,\"column_start\":5,\"is_primary\":true}}],\"children\":[{{\"spans\":[{{\
         \"file_name\":\"{THE_MOVED_TEST_BINARY}\",\"byte_start\":{start},\"byte_end\":{end},\
         \"suggested_replacement\":\"\",\"suggestion_applicability\":\"MachineApplicable\"}}]}}]}}\n",
        name + "std::collections::HashMap".len(),
    )
}

/// The first argument after the startup option of each Bazel the run started, and every program it
/// started by file name.
fn what_ran(spawns: &CollectedSpawns) -> (Vec<String>, Vec<String>) {
    let mut commands = Vec::new();
    let mut programs = Vec::new();
    for (process, _) in spawns.processes() {
        let program = Path::new(&process.program)
            .file_name()
            .expect("a program has a name")
            .to_string_lossy()
            .into_owned();
        if program == "bazel" {
            // The host's own settings are there or not depending on where this runs.
            let own = |argument: &&String| !argument.starts_with("--bazelrc=");
            let arguments: Vec<&str> = process
                .args
                .iter()
                .filter(own)
                .map(String::as_str)
                .collect();
            commands.push(arguments[..2].join(" "));
        }
        programs.push(program);
    }
    (commands, programs)
}

#[tokio::test(flavor = "multi_thread")]
async fn checks_the_touched_packages_with_bazel_and_runs_no_cargo() {
    // Given
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);
    let spawns = CollectedSpawns::default();

    // When
    let (summary, _) =
        moving_the_test_binary_checked_by(&workspace, bazel, spawns.recorder()).await;

    // Then
    assert_eq!(
        summary,
        Ok(RunSummary {
            applied: 1,
            total: 1,
            stopped_early: false,
        })
    );
    let (commands, programs) = what_ran(&spawns);
    assert_eq!(
        commands.first().map(String::as_str),
        Some("--nohome_rc build")
    );
    assert!(
        !programs.iter().any(|program| program == "cargo"),
        "{programs:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn removes_the_import_bazel_s_diagnostics_file_reports_unused() {
    // Given a test binary with an unused import, which only the passing build's file reports
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    workspace.rewriting(THE_TEST_BINARY, A_TEST_WITH_AN_UNUSED_IMPORT);
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(
        stand_in.path(),
        &[("unused-import", &the_unused_import_warning())],
    );

    // When
    let (summary, said) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then
    summary.expect("the apply succeeds");
    assert!(
        !workspace.read(THE_MOVED_TEST_BINARY).contains("HashMap"),
        "the import is still there"
    );
    assert!(
        said.contains(&format!(
            "tidied: removed 1 unused import(s) from {THE_MOVED_TEST_BINARY}"
        )),
        "{said:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn declares_in_the_destination_s_build_file_what_the_moved_test_depends_on() {
    // Given a test binary that reads the crate it is leaving
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    workspace.rewriting(
        THE_TEST_BINARY,
        "use origin::level;\n\n#[test]\nfn reads() {\n    assert_eq!(level(), 2);\n}\n",
    );
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);

    // When
    let (summary, _) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then
    summary.expect("the apply succeeds");
    assert_eq!(
        workspace.read("crates/destination/BUILD.bazel"),
        "tddy_rust_crate(\n    name = \"destination\",\n    dev_deps = [\n        \
         \"//crates/origin\",\n    ],\n)\n"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_a_tree_bazel_cannot_build_before_writing_anything() {
    // Given
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[("broken", A_FAILED_BUILD)]);

    // When
    let (refused, _) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then
    let refusal = refused.expect_err("a tree that does not compile is refused");
    assert!(
        refusal.starts_with(
            "the tree does not compile before the plan runs: `bazel build //crates/destination/... \
             //crates/origin/...` fails"
        ),
        "{refusal}"
    );
    assert!(
        refusal.ends_with("\ncrates/origin/src/lib.rs:2:5: error[E0308]: mismatched types"),
        "{refusal}"
    );
    assert!(workspace.holds(THE_TEST_BINARY), "the plan was applied");
}

#[tokio::test(flavor = "multi_thread")]
async fn fails_an_apply_that_leaves_a_tree_bazel_cannot_build() {
    // Given
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[("broken-once-moved", A_FAILED_BUILD)]);

    // When
    let (refused, _) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then
    let refusal = refused.expect_err("an apply whose result does not build is a failed run");
    assert!(
        refusal.starts_with(
            "1 of 1 operation(s) were applied, and the tree no longer compiles: `bazel build \
             //crates/destination/... //crates/origin/...` fails."
        ),
        "{refusal}"
    );
    assert!(
        refusal.ends_with("crates/origin/src/lib.rs:2:5: error[E0308]: mismatched types"),
        "{refusal}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_a_bazel_workspace_whose_package_no_build_file_declares() {
    // Given a Bazel workspace whose origin crate has no BUILD.bazel
    let workspace = a_workspace_whose_test_binary_stands_alone();
    workspace.rewriting("MODULE.bazel", "bazel_dep(name = \"rules_rust\")\n");
    workspace.rewriting("crates/destination/BUILD.bazel", "");
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);
    let spawns = CollectedSpawns::default();

    // When
    let (refused, _) =
        moving_the_test_binary_checked_by(&workspace, bazel, spawns.recorder()).await;

    // Then
    let refusal = refused.expect_err("a package Bazel cannot check is refused");
    assert!(
        refusal.contains("no BUILD.bazel declares `origin` (crates/origin)"),
        "{refusal}"
    );
    assert!(workspace.holds(THE_TEST_BINARY), "the plan was applied");
    let (commands, programs) = what_ran(&spawns);
    assert!(
        commands.is_empty() && !programs.iter().any(|program| program == "cargo"),
        "{programs:?}"
    );
}

/// The fake language server started at `workspace` as a Bazel root's is: told what `bazel`
/// describes there, and answering a rename only from a description naming `needed`.
async fn a_server_told_what_bazel_builds(
    workspace: &AFixtureWorkspace,
    bazel: Bazel,
    needed: &str,
) -> (LspRegistry, Arc<tddy_lsp::client::LspClient>) {
    let mut launch = LaunchSpec::new(tddy_workspace_bins::absolute_program(env!(
        "CARGO_BIN_EXE_fake_lsp"
    )))
    .with_capabilities(client_capabilities())
    .with_initialization_options(server_settings())
    .with_root_settings(RootSettings::new(BazelProject::with(
        bazel,
        tddy_fs_testing::disk_fs(),
    )));
    launch.args = vec![
        "--renames-only-with-project".to_string(),
        needed.to_string(),
    ];
    let mut allow = LspAllowList::new();
    allow.allow(LanguageId::RUST, launch);
    let registry = LspRegistry::new(allow, Arc::new(MemTasks::new()), Duration::from_secs(60));
    let service = registry
        .get_or_spawn(LspKey {
            root: workspace.path().to_path_buf(),
            language: LanguageId::RUST,
        })
        .await
        .expect("the fake language server starts");
    let client = Arc::clone(&service.client);
    (registry, client)
}

/// Rename the function `reads`, where [`THE_TEST_BINARY`] declares it once it has moved.
fn renaming_the_moved_test() -> RefactorOp {
    let at = |col| Position { line: 4, col };
    RefactorOp {
        id: None,
        op: RefactorKind::RenameSymbol,
        anchor: Anchor::Range {
            file: THE_MOVED_TEST_BINARY.to_string(),
            start: at(4),
            end: at(9),
        },
        name: Some("reads_the_level".to_string()),
        to: None,
        variant: None,
        with_private_deps: false,
        reexport: None,
        to_file: false,
        also: Vec::new(),
        group: None,
        type_: None,
        expr: None,
        order: Vec::new(),
        canonical_paths: false,
        to_type: None,
        callee: None,
        action: None,
    }
}

/// The move of [`THE_TEST_BINARY`] to the destination crate.
fn moving_the_test() -> RefactorOp {
    RefactorOp {
        op: RefactorKind::MoveTestBinaryToCrate,
        anchor: Anchor::Symbol {
            file: THE_TEST_BINARY.to_string(),
            path: "golden".to_string(),
        },
        name: None,
        to: Some("crates/destination".to_string()),
        ..renaming_the_moved_test()
    }
}

#[tokio::test(flavor = "multi_thread")]
async fn asks_the_next_operation_of_a_server_told_the_dependency_an_earlier_one_declared() {
    // Given a test binary that reads the crate it is leaving, and a server that can rename in it
    // only once its description says the destination depends on that crate
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    workspace.rewriting(
        THE_TEST_BINARY,
        "use origin::level;\n\n#[test]\nfn reads() {\n    assert_eq!(level(), 2);\n}\n",
    );
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);
    let (_servers, client) =
        a_server_told_what_bazel_builds(&workspace, bazel.clone(), "//crates/origin").await;
    // The move's own anchor is the only file the plan's snapshot can hash before it runs.
    let plan = workspace.a_plan_of(&[moving_the_test()]);
    let mut lines = std::fs::read_to_string(&plan).expect("the plan");
    lines.push_str(&serde_json::to_string(&renaming_the_moved_test()).expect("serialises"));
    lines.push('\n');
    std::fs::write(&plan, lines).expect("the plan is written");

    // When
    let (summary, said) = applying_checked_by(
        &workspace,
        plan,
        client,
        bazel,
        CollectedSpawns::default().recorder(),
    )
    .await;

    // Then
    assert_eq!(
        summary,
        Ok(RunSummary {
            applied: 2,
            total: 2,
            stopped_early: false,
        }),
        "{said:?}"
    );
    assert!(
        workspace
            .read(THE_MOVED_TEST_BINARY)
            .contains("fn reads_the_level()"),
        "{}",
        workspace.read(THE_MOVED_TEST_BINARY)
    );
}

/// A second test binary of the origin crate, which needs nothing but itself.
const ANOTHER_TEST_BINARY: &str = "crates/origin/tests/silver.rs";

/// What a run says when it goes on with a server that is told what an operation changed.
const A_FRESH_SERVER: &str = "going on with a fresh rust-analyzer";

/// The move of [`ANOTHER_TEST_BINARY`] to the destination crate.
fn moving_the_other_test() -> RefactorOp {
    RefactorOp {
        anchor: Anchor::Symbol {
            file: ANOTHER_TEST_BINARY.to_string(),
            path: "silver".to_string(),
        },
        ..moving_the_test()
    }
}

/// A Bazel workspace with two test binaries to move, the first reading the crate it is leaving.
fn a_bazel_workspace_with_two_tests_to_move() -> AFixtureWorkspace {
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    workspace.rewriting(
        THE_TEST_BINARY,
        "use origin::level;\n\n#[test]\nfn reads() {\n    assert_eq!(level(), 2);\n}\n",
    );
    workspace.rewriting(
        ANOTHER_TEST_BINARY,
        "#[test]\nfn doubles() {\n    assert_eq!(1 + 1, 2);\n}\n",
    );
    workspace.tracked_by_git()
}

/// How many times the run went on with a fresh server.
fn fresh_servers(said: &[String]) -> usize {
    said.iter()
        .filter(|line| line.contains(A_FRESH_SERVER))
        .count()
}

#[tokio::test(flavor = "multi_thread")]
async fn moves_a_second_test_binary_with_the_server_the_run_started_with() {
    // Given two test binaries to move, the first move changing what is built
    let workspace = a_bazel_workspace_with_two_tests_to_move();
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);
    let (_servers, client) =
        a_server_told_what_bazel_builds(&workspace, bazel.clone(), "//crates/origin").await;
    let plan = workspace.a_plan_of(&[moving_the_test(), moving_the_other_test()]);

    // When
    let (summary, said) = applying_checked_by(
        &workspace,
        plan,
        client,
        bazel,
        CollectedSpawns::default().recorder(),
    )
    .await;

    // Then both moved, and the server, which neither move asks anything, was left alone
    assert_eq!(
        summary,
        Ok(RunSummary {
            applied: 2,
            total: 2,
            stopped_early: false,
        }),
        "{said:?}"
    );
    assert!(workspace.holds("crates/destination/tests/silver.rs"));
    assert_eq!(fresh_servers(&said), 0, "{said:#?}");
}

#[tokio::test(flavor = "multi_thread")]
async fn starts_one_fresh_server_for_what_several_test_moves_changed() {
    // Given two test moves and then a rename, which the server answers only once its description
    // says the destination depends on the origin
    let workspace = a_bazel_workspace_with_two_tests_to_move();
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);
    let (_servers, client) =
        a_server_told_what_bazel_builds(&workspace, bazel.clone(), "//crates/origin").await;
    // The moves' own anchors are the only files the plan's snapshot can hash before it runs.
    let plan = workspace.a_plan_of(&[moving_the_test(), moving_the_other_test()]);
    let mut lines = std::fs::read_to_string(&plan).expect("the plan");
    lines.push_str(&serde_json::to_string(&renaming_the_moved_test()).expect("serialises"));
    lines.push('\n');
    std::fs::write(&plan, lines).expect("the plan is written");

    // When
    let (summary, said) = applying_checked_by(
        &workspace,
        plan,
        client,
        bazel,
        CollectedSpawns::default().recorder(),
    )
    .await;

    // Then
    assert_eq!(
        summary,
        Ok(RunSummary {
            applied: 3,
            total: 3,
            stopped_early: false,
        }),
        "{said:?}"
    );
    assert_eq!(fresh_servers(&said), 1, "{said:#?}");
    assert!(
        workspace
            .read(THE_MOVED_TEST_BINARY)
            .contains("fn reads_the_level()"),
        "{}",
        workspace.read(THE_MOVED_TEST_BINARY)
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_to_move_a_test_the_origin_s_build_file_names() {
    // Given a test binary its build file leaves out of the Bazel build
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    workspace.rewriting(
        "crates/origin/BUILD.bazel",
        "tddy_rust_crate(\n    name = \"origin\",\n    excluded_tests = [\"tests/golden.rs\"],\n)\n",
    );
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);

    // When
    let (refused, _) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then
    let refusal = refused.expect_err("a move that would leave the mention behind is refused");
    assert!(
        refusal.contains("`crates/origin/BUILD.bazel` names `tests/golden.rs`"),
        "{refusal}"
    );
    assert!(workspace.holds(THE_TEST_BINARY), "the plan was applied");
}

#[tokio::test(flavor = "multi_thread")]
async fn notes_the_settings_the_origin_gives_every_test_which_a_move_does_not_carry() {
    // Given an origin that runs its tests with data and variables of its own
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    workspace.rewriting(
        "crates/origin/BUILD.bazel",
        "tddy_rust_crate(\n    name = \"origin\",\n    test_data = [\"golden.txt\"],\n    test_run_env = {},\n)\n",
    );
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(stand_in.path(), &[]);

    // When
    let (summary, said) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then
    summary.expect("the apply succeeds");
    assert!(
        said.iter().any(|line| line.contains(
            "`crates/origin/BUILD.bazel` gives every test of its package `test_data`, \
             `test_run_env`, which a move does not carry"
        )),
        "{said:?}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn names_a_written_file_no_bazel_target_compiles() {
    // Given a Bazel workspace where the moved test is a source of no target
    let workspace = a_bazel_workspace(a_workspace_whose_test_binary_stands_alone());
    let stand_in = tempfile::tempdir().expect("a directory for the stand-in");
    let bazel = a_stand_in_bazel(
        stand_in.path(),
        &[("unlisted", "crates/destination/tests/golden.rs\n")],
    );

    // When
    let (summary, said) =
        moving_the_test_binary_checked_by(&workspace, bazel, CollectedSpawns::default().recorder())
            .await;

    // Then the run says the check did not read it, and nothing else
    summary.expect("the apply succeeds");
    let unchecked: Vec<&String> = said
        .iter()
        .filter(|line| line.starts_with("not checked:"))
        .collect();
    assert_eq!(
        unchecked,
        [
            "not checked: `crates/destination/tests/golden.rs` is a source of no Bazel target, so \
             `bazel build` did not compile it"
        ]
    );
}
