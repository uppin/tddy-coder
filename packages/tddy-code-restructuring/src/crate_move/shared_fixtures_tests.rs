//! In a Bazel workspace, a moved test binary reads the module files it left behind through the group its
//! old package has of them, and the lock file is the reader's to bring up to date.

use super::contract_crates_tests::{a_workspace_with_interfaces, AWorkspace};
use super::{read_test_binary_move, test_binary_resolution};
use crate::plan::Plan;

const MOVING_THE_TEST: &str = r#"{"op":"move_test_binary_to_crate","anchor":{"kind":"symbol","file":"crates/origin/tests/golden.rs","path":"golden"},"to":"crates/destination"}"#;

/// A workspace whose moving test declares `mod support;`, which reads `support`.
fn a_workspace_with_a_fixture(support: &str) -> AWorkspace {
    a_workspace_with_interfaces()
        .with("crates/origin/tests/golden.rs", "mod support;\n")
        .with("crates/origin/tests/support/mod.rs", support)
}

/// What the move of the test tells its reader.
fn notes_of_the_move_in(workspace: &AWorkspace) -> String {
    let plan = format!("{{\"v\":1,\"snapshot\":{{}}}}\n{MOVING_THE_TEST}\n");
    let plan = Plan::parse(&plan).expect("the plan parses");
    let workspace = workspace.workspace();
    let moving = read_test_binary_move(&workspace, &plan.ops[0]).expect("it is a test binary");
    test_binary_resolution(&workspace, &moving)
        .expect("the move resolves")
        .notes
        .join("\n")
}

#[test]
fn the_destination_lists_the_files_its_test_reads_from_the_origin() {
    // Given a fixture that names an interface
    let workspace =
        a_workspace_with_a_fixture("use clock_api::api::Tick;\n\npub fn of(_: Tick) {}\n");

    // When the test that declares it is moved
    let build_file = workspace.reading_after(MOVING_THE_TEST, "crates/destination/BUILD.bazel");

    // Then Bazel gives the destination's tests the file, and the crate it names
    assert_eq!(
        build_file,
        "load(\"//bazel:rust.bzl\", \"tddy_rust_crate\")\n\ntddy_rust_crate(\n    name = \"destination\",\n    \
         dev_deps = [\n        \"//crates/clock/api\",\n    ],\n    \
         test_compile_data = [\n        \"//crates/origin:origin-cargo-files\",\n    ],\n)\n"
    );
}

#[test]
fn a_test_moved_back_to_its_fixture_lists_no_files() {
    // Given a fixture of the destination's, which the test places itself
    let workspace = a_workspace_with_interfaces()
        .with(
            "crates/origin/tests/golden.rs",
            "#[path = \"../../destination/tests/support/mod.rs\"]\nmod support;\n",
        )
        .with("crates/destination/tests/support/mod.rs", "");
    let before = workspace
        .workspace()
        .read("crates/destination/BUILD.bazel")
        .expect("the build file is there");

    // Then its build file needs nothing new, and the path is the short one
    assert_eq!(
        workspace.reading_after(MOVING_THE_TEST, "crates/destination/BUILD.bazel"),
        before
    );
    assert_eq!(
        workspace.reading_after(MOVING_THE_TEST, "crates/destination/tests/golden.rs"),
        "#[path = \"support/mod.rs\"]\nmod support;\n"
    );
}

#[test]
fn refuses_a_fixture_of_a_package_with_no_group_of_its_files() {
    // Given an origin built by another rule
    let workspace = a_workspace_with_a_fixture("").with(
        "crates/origin/BUILD.bazel",
        "rust_library(\n    name = \"origin\",\n)\n",
    );

    // When the move is resolved
    let refusal = workspace
        .resolving(MOVING_THE_TEST)
        .expect_err("Bazel could not give the destination the file");

    // Then the file and the package are named
    assert!(
        refusal.contains("would read `crates/origin/tests/support/mod.rs` from `crates/origin`"),
        "{refusal}"
    );
}

#[test]
fn a_move_that_changes_a_manifest_says_the_lock_file_is_behind() {
    // Given a fixture that names the crate the test leaves, a dependency the destination gains
    let workspace = a_workspace_with_a_fixture("pub use origin::prompt;\n")
        .with("crates/origin/src/prompt.rs", "");

    // Then the reader is told how to bring the lock file up to date
    let notes = notes_of_the_move_in(&workspace);
    assert!(
        notes.contains("changes `crates/destination/Cargo.toml`")
            && notes.contains("//:crates_repin"),
        "{notes}"
    );
}

#[test]
fn a_move_that_changes_no_manifest_says_nothing_of_the_lock_file() {
    // Given a fixture that names nothing
    let workspace = a_workspace_with_a_fixture("");

    // Then there is nothing to do after the move
    assert_eq!(notes_of_the_move_in(&workspace), "");
}
