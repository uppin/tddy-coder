//! Anything outside the contract exits 2 and says so — never a guess, never real git.

mod support;

use support::{stub_git, Outcome, FIXED_IDENTITY};
use tddy_git_stub::{run, Context, UNSUPPORTED_EXIT};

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
fn a_refused_invocation_reads_no_stdin_so_it_cannot_block_on_it() {
    // Given a stdin source that panics when read, like a pipe that never ends
    let dir = a_directory();
    let ctx = || Context {
        cwd: dir.path().to_path_buf(),
        env: Vec::new(),
        stdout: Box::new(|_| {}),
        stderr: Box::new(|_| {}),
        stdin: Box::new(|| panic!("a refused invocation must not read stdin")),
    };
    // When the subcommand is outside the contract, or its flag is
    for argv in [
        ["rev-list", "--count", "HEAD", "--not", "--remotes", "--"].as_slice(),
        ["status", "--bogus"].as_slice(),
        ["--bare", "status"].as_slice(),
    ] {
        let args: Vec<String> = argv.iter().map(|a| a.to_string()).collect();
        // Then it refuses without touching stdin, so no open pipe can hang it
        assert_eq!(run(&args, &ctx()), UNSUPPORTED_EXIT, "argv was: {argv:?}");
    }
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
        &[("GIT_OBJECT_DIRECTORY", "/elsewhere/objects")],
        &["status"],
    );
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(
        outcome.stderr.contains("GIT_OBJECT_DIRECTORY"),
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

fn a_repository_with_one_commit() -> tempfile::TempDir {
    let dir = a_directory();
    let git = |args: &[&str]| stub_git(dir.path(), FIXED_IDENTITY, args);
    git(&["init", "-q", "-b", "main"]);
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    git(&["add", "a.txt"]);
    git(&["commit", "-q", "-m", "one"]);
    dir
}

fn assert_refused(outcome: &Outcome, argv: &str) {
    assert_eq!(
        outcome.code, UNSUPPORTED_EXIT,
        "stderr was: {}",
        outcome.stderr
    );
    assert!(
        outcome.stderr.contains(&format!("git {argv}")),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn an_option_outside_the_contract_is_refused_not_guessed() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = stub_git(dir.path(), &[], &["status", "--bogus"]);
    // Then
    assert_refused(&outcome, "status --bogus");
}

#[test]
fn a_patch_in_log_output_is_refused_as_diff_capability() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = stub_git(dir.path(), &[], &["log", "-p"]);
    // Then
    assert_refused(&outcome, "log -p");
}

#[test]
fn a_commit_without_a_message_is_refused_because_the_stub_has_no_editor() {
    // Given
    let dir = a_repository_with_one_commit();
    std::fs::write(dir.path().join("b.txt"), "two\n").unwrap();
    stub_git(dir.path(), &[], &["add", "b.txt"]);
    // When
    let outcome = stub_git(dir.path(), FIXED_IDENTITY, &["commit"]);
    // Then
    assert_refused(&outcome, "commit");
}

#[test]
fn a_reflog_revision_is_refused_because_the_stub_keeps_no_reflog() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = stub_git(dir.path(), &[], &["rev-parse", "HEAD@{1}"]);
    // Then
    assert_refused(&outcome, "rev-parse HEAD@{1}");
}

#[test]
fn a_repository_with_a_hook_is_refused_because_the_stub_runs_no_programs() {
    // Given
    let dir = a_repository_with_one_commit();
    std::fs::create_dir_all(dir.path().join(".git/hooks")).unwrap();
    std::fs::write(dir.path().join(".git/hooks/pre-commit"), "#!/bin/sh\n").unwrap();
    // When
    let outcome = stub_git(
        dir.path(),
        FIXED_IDENTITY,
        &["commit", "--allow-empty", "-m", "x"],
    );
    // Then
    assert_refused(&outcome, "commit --allow-empty -m x");
}

#[test]
fn a_worktree_subcommand_outside_the_contract_is_refused() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = stub_git(dir.path(), &[], &["worktree", "lock", "x"]);
    // Then
    assert_refused(&outcome, "worktree lock x");
}

#[test]
fn a_namespace_environment_variable_is_refused_because_the_stub_ignores_namespaces() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = stub_git(dir.path(), &[("GIT_NAMESPACE", "ns")], &["status"]);
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(
        outcome.stderr.contains("GIT_NAMESPACE"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn a_global_config_other_than_dev_null_is_refused_because_the_stub_reads_none() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = stub_git(
        dir.path(),
        &[("GIT_CONFIG_GLOBAL", "/some/gitconfig")],
        &["status"],
    );
    // Then
    assert_eq!(outcome.code, UNSUPPORTED_EXIT);
    assert!(
        outcome.stderr.contains("GIT_CONFIG_GLOBAL"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn a_network_remote_url_is_refused_because_only_local_paths_are_in_the_contract() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(
        dir.path(),
        &[],
        &["clone", "ssh://example.com/repo.git", "copy"],
    );
    // Then
    assert_refused(&outcome, "clone ssh://example.com/repo.git copy");
    assert!(
        outcome.stderr.contains("only local paths"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn an_https_remote_url_is_refused_on_ls_remote() {
    // Given
    let dir = a_directory();
    // When
    let outcome = stub_git(
        dir.path(),
        &[],
        &["ls-remote", "https://example.com/repo.git"],
    );
    // Then
    assert_refused(&outcome, "ls-remote https://example.com/repo.git");
    assert!(
        outcome.stderr.contains("only local paths"),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn an_ssh_like_scp_path_is_stored_on_remote_add_and_refused_at_transfer() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let added = stub_git(
        dir.path(),
        &[],
        &["remote", "add", "origin", "git@example.com:repo.git"],
    );
    // Then it stores, like git: only the transfer refuses a non-local remote
    assert_eq!(added.code, 0, "stderr was: {}", added.stderr);
    let fetched = stub_git(dir.path(), &[], &["fetch", "origin"]);
    assert_refused(&fetched, "fetch origin");
    assert!(
        fetched.stderr.contains("only local paths"),
        "stderr was: {}",
        fetched.stderr
    );
}
