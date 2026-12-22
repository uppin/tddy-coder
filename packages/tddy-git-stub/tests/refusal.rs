//! Anything outside the contract exits 2 and says so — never a guess, never real git.

mod support;

use support::stub_git;
use tddy_git_stub::UNSUPPORTED_EXIT;

fn a_directory() -> tempfile::TempDir {
    tempfile::tempdir().unwrap()
}

#[test]
fn a_subcommand_outside_the_contract_exits_2_naming_the_argv() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(dir.path(), &[], &["bisect", "start"]);
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(
        outcome
            .stderr
            .starts_with("tddy-git-stub: unsupported: git bisect start"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn the_refusal_points_at_the_crate_that_holds_the_contract() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(dir.path(), &[], &["gc"]);
    // Then
    assert!(
        outcome.stderr.contains("packages/tddy-git-stub"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn an_unknown_global_option_is_refused_before_the_subcommand() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(dir.path(), &[], &["--bare", "status"]);
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(
        outcome.stderr.contains("global option `--bare`"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn an_environment_variable_the_contract_does_not_honour_is_refused() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(
        dir.path(),
        &[("GIT_INDEX_FILE", "/elsewhere/index")],
        &["status"],
    );
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(
        outcome.stderr.contains("GIT_INDEX_FILE"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn no_subcommand_at_all_is_refused() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(dir.path(), &[], &[]);
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(outcome.stdout.is_empty());
}

#[test]
fn the_stub_never_spawns_a_process() {
    // Given
    let sources = std::fs::read_to_string(support::crate_dir().join("src/lib.rs")).unwrap()
        + &std::fs::read_to_string(support::crate_dir().join("src/main.rs")).unwrap();
    // When
    let spawns = sources.matches("Command::new").count();
    // Then
    assert_eq!(
        spawns, 0,
        "the stub must answer every call itself, never run another program"
    );
}
