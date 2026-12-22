//! The helper answers for the test that calls it: the directory it resolves is the one cargo built
//! this very test executable into, whichever profile that was. Every assertion here holds unchanged
//! under `cargo test` and `cargo test --release`.
//!
//! The override variable is cleared once, before any test reads it, so a CI job that exports it
//! for the suites it stages cannot make these tests describe the staged directory instead.

use std::path::PathBuf;
use std::sync::Once;

use tddy_workspace_bins::{
    built_workspace_bin, workspace_bin, workspace_bin_dir, workspace_example, WORKSPACE_BIN_DIR_ENV,
};

static CLEAR_OVERRIDE: Once = Once::new();

fn without_an_override() {
    CLEAR_OVERRIDE.call_once(|| std::env::remove_var(WORKSPACE_BIN_DIR_ENV));
}

fn this_test_executables_directory() -> PathBuf {
    std::env::current_exe()
        .expect("the running test knows its own executable")
        .parent()
        .expect("a test executable lives in a directory")
        .to_path_buf()
}

#[test]
fn the_bin_dir_is_the_profile_directory_this_test_runs_from() {
    // Given
    without_an_override();

    // When
    let dir = workspace_bin_dir();

    // Then it is the directory above `deps/` (cargo's layout: `<profile>/deps/<test>`) or, where
    // the build tool puts a test executable straight into its output directory, that directory
    let built_into = this_test_executables_directory();
    assert!(
        dir.join("deps") == built_into || dir == built_into,
        "{dir:?} is not where {built_into:?} was built"
    );
}

#[test]
fn a_binary_is_named_inside_the_bin_dir() {
    // Given
    without_an_override();

    // When
    let tools = workspace_bin("tddy-tools");

    // Then
    assert_eq!(
        tools,
        workspace_bin_dir().join(format!("tddy-tools{}", std::env::consts::EXE_SUFFIX))
    );
}

#[test]
fn an_example_is_named_inside_the_examples_dir() {
    // Given
    without_an_override();

    // When
    let echo_server = workspace_example("echo_server");

    // Then
    assert_eq!(
        echo_server,
        workspace_bin_dir()
            .join("examples")
            .join(format!("echo_server{}", std::env::consts::EXE_SUFFIX))
    );
}

#[test]
#[should_panic(expected = "is not built")]
fn a_missing_binary_is_a_stated_failure_naming_its_path() {
    // Given
    without_an_override();

    // When
    built_workspace_bin("tddy-no-such-binary");
}
