//! The error exits and messages of the local contract, with git's own wording.

mod support;

use std::path::Path;

use support::{stub_git, Outcome, FIXED_IDENTITY};
use tempfile::TempDir;

/// How often a ref is moved while the refs are listed: enough for a listing to land inside a write.
const MOVES_OF_THE_REF: usize = 2_000;

fn git(dir: &Path, args: &[&str]) -> Outcome {
    stub_git(dir, FIXED_IDENTITY, args)
}

fn an_empty_directory() -> TempDir {
    tempfile::tempdir().unwrap()
}

fn an_unborn_repository() -> TempDir {
    let dir = an_empty_directory();
    git(dir.path(), &["init", "-q", "-b", "main"]);
    dir
}

fn a_repository_with_a_staged_file() -> TempDir {
    let dir = an_unborn_repository();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    dir
}

fn a_repository_with_one_commit() -> TempDir {
    let dir = a_repository_with_a_staged_file();
    git(dir.path(), &["commit", "-q", "-m", "one"]);
    dir
}

fn assert_fails(outcome: &Outcome, code: i32, stderr_starts_with: &str) {
    assert_eq!(outcome.code, code, "stderr was: {}", outcome.stderr);
    assert!(
        outcome.stderr.starts_with(stderr_starts_with),
        "stderr was: {}",
        outcome.stderr
    );
}

#[test]
fn status_outside_a_repository_is_fatal_with_gits_wording() {
    // Given
    let dir = an_empty_directory();
    // When
    let outcome = git(dir.path(), &["status"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: not a git repository (or any of the parent directories): .git\n",
    );
}

#[test]
fn log_on_an_unborn_branch_names_the_branch() {
    // Given
    let dir = an_unborn_repository();
    // When
    let outcome = git(dir.path(), &["log"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: your current branch 'main' does not have any commits yet\n",
    );
}

#[test]
fn checkout_of_an_unknown_name_is_a_pathspec_error() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["checkout", "nosuch"]);
    // Then
    assert_fails(
        &outcome,
        1,
        "error: pathspec 'nosuch' did not match any file(s) known to git\n",
    );
}

#[test]
fn add_of_a_missing_path_is_fatal() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["add", "nosuch"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: pathspec 'nosuch' did not match any files\n",
    );
}

#[test]
fn commit_with_an_empty_message_aborts() {
    // Given
    let dir = a_repository_with_a_staged_file();
    // When
    let outcome = git(dir.path(), &["commit", "-m", ""]);
    // Then
    assert_fails(
        &outcome,
        1,
        "Aborting commit due to empty commit message.\n",
    );
}

#[test]
fn commit_with_a_malformed_author_is_fatal() {
    // Given
    let dir = a_repository_with_a_staged_file();
    // When
    let outcome = git(dir.path(), &["commit", "-m", "x", "--author=bad"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: --author 'bad' is not 'Name <email>' and matches no existing author\n",
    );
}

#[test]
fn branch_create_over_an_existing_name_is_fatal() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["branch", "main"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: a branch named 'main' already exists\n",
    );
}

#[test]
fn branch_delete_of_a_missing_name_is_an_error() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["branch", "-d", "nosuch"]);
    // Then
    assert_fails(&outcome, 1, "error: branch 'nosuch' not found\n");
}

#[test]
fn branch_rename_of_a_missing_name_is_fatal() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["branch", "-m", "nosuch", "other"]);
    // Then
    assert_fails(&outcome, 128, "fatal: no branch named 'nosuch'\n");
}

#[test]
fn switch_to_an_unknown_name_is_an_invalid_reference() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["switch", "nosuch"]);
    // Then
    assert_fails(&outcome, 128, "fatal: invalid reference: nosuch\n");
}

#[test]
fn worktree_remove_of_an_unknown_path_is_fatal() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["worktree", "remove", "nosuch"]);
    // Then
    assert_fails(&outcome, 128, "fatal: 'nosuch' is not a working tree\n");
}

#[test]
fn init_with_a_bad_branch_name_is_fatal() {
    // Given
    let dir = an_empty_directory();
    // When
    let outcome = git(dir.path(), &["init", "-b", "bad name"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: invalid initial branch name: 'bad name'\n",
    );
}

#[test]
fn rev_parse_verify_of_a_missing_name_needs_a_single_revision() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["rev-parse", "--verify", "nosuch"]);
    // Then
    assert_fails(&outcome, 128, "fatal: Needed a single revision\n");
}

#[test]
fn cat_file_of_a_missing_name_is_not_a_valid_object() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["cat-file", "-p", "nosuch"]);
    // Then
    assert_fails(&outcome, 128, "fatal: Not a valid object name nosuch\n");
}

#[test]
fn mv_of_a_missing_source_is_a_bad_source() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["mv", "nosuch", "elsewhere"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: bad source, source=nosuch, destination=elsewhere\n",
    );
}

#[test]
fn rm_of_a_missing_path_is_fatal() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["rm", "nosuch"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: pathspec 'nosuch' did not match any files\n",
    );
}

#[test]
fn clean_without_force_refuses_to_clean() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["clean"]);
    // Then
    assert_fails(&outcome, 128, "fatal: clean.requireForce defaults to true and neither -i, -n, nor -f given; refusing to clean\n");
}

#[test]
fn a_missing_directory_for_dash_c_is_fatal() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["-C", "nosuchdir", "status"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "fatal: cannot change to 'nosuchdir': No such file or directory\n",
    );
}

#[test]
fn a_short_option_missing_its_value_is_a_usage_error() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["checkout", "-b"]);
    // Then
    assert_fails(&outcome, 129, "error: switch `b' requires a value\n");
}

#[test]
fn rev_parse_of_an_unborn_head_echoes_the_name_then_reports_it_ambiguous() {
    // Given
    let dir = an_unborn_repository();
    // When
    let outcome = git(dir.path(), &["rev-parse", "HEAD"]);
    // Then
    assert_eq!(outcome.stdout, "HEAD\n");
    assert_fails(
        &outcome,
        128,
        "fatal: ambiguous argument 'HEAD': unknown revision or path not in the working tree.\n",
    );
}

#[test]
fn commit_without_any_identity_says_who_to_tell() {
    // Given
    let dir = a_repository_with_a_staged_file();
    // When
    let outcome = stub_git(dir.path(), &[], &["commit", "-q", "-m", "x"]);
    // Then
    assert_fails(
        &outcome,
        128,
        "Author identity unknown\n\n*** Please tell me who you are.\n",
    );
}

#[test]
fn nothing_to_commit_prints_the_status_and_exits_1() {
    // Given
    let dir = a_repository_with_one_commit();
    // When
    let outcome = git(dir.path(), &["commit", "-m", "again"]);
    // Then
    assert_eq!(outcome.code, 1);
    assert_eq!(
        outcome.stdout,
        "On branch main\nnothing to commit, working tree clean\n"
    );
}

#[test]
fn a_commit_takes_its_identity_from_the_repository_config_when_the_environment_names_none() {
    // Given
    let dir = a_repository_with_a_staged_file();
    for (key, value) in [("user.name", "Ada"), ("user.email", "ada@example.com")] {
        stub_git(dir.path(), &[], &["config", key, value]);
    }
    // When
    let commit = stub_git(dir.path(), &[], &["commit", "-q", "-m", "x"]);
    let log = stub_git(dir.path(), &[], &["log", "--format=%an <%ae>"]);
    // Then
    assert_eq!(commit.code, 0, "stderr was: {}", commit.stderr);
    assert_eq!(log.stdout, "Ada <ada@example.com>\n");
}

#[test]
fn an_editor_named_in_the_environment_changes_nothing() {
    // Given
    let dir = an_empty_directory();
    let env: Vec<(&str, &str)> = FIXED_IDENTITY
        .iter()
        .copied()
        .chain([("GIT_EDITOR", "true"), ("GIT_PAGER", "cat")])
        .collect();
    // When
    let outcome = stub_git(dir.path(), &env, &["init", "-q", "-b", "main"]);
    // Then
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
}

#[test]
fn the_version_names_the_stub_and_the_release_it_follows() {
    // Given
    let dir = an_empty_directory();
    // When
    let outcome = git(dir.path(), &["--version"]);
    // Then
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert_eq!(outcome.stdout, "git version 2.43.0 (tddy-git-stub)\n");
}

#[test]
fn a_scratch_index_is_used_instead_of_the_worktrees_own_and_leaves_it_alone() {
    // Given
    let dir = an_unborn_repository();
    std::fs::write(dir.path().join("a.txt"), "one\n").unwrap();
    let scratch = dir.path().join(".git").join("scratch-index");
    let env: Vec<(&str, &str)> = FIXED_IDENTITY
        .iter()
        .copied()
        .chain([("GIT_INDEX_FILE", scratch.to_str().unwrap())])
        .collect();
    // When
    let added = stub_git(dir.path(), &env, &["add", "-A"]);
    let tree = stub_git(dir.path(), &env, &["write-tree"]);
    let status = git(dir.path(), &["status", "--porcelain"]);
    // Then
    assert_eq!(added.code, 0, "{}", added.stderr);
    assert_eq!(tree.code, 0, "{}", tree.stderr);
    assert_eq!(tree.stdout.trim().len(), 40, "tree id: {}", tree.stdout);
    assert!(scratch.is_file(), "the scratch index was written");
    assert_eq!(
        status.stdout, "?? a.txt\n",
        "the worktree's own index is untouched"
    );
}

#[test]
fn a_hooks_path_of_dev_null_means_no_hook_runs_even_when_one_is_installed() {
    // Given
    let dir = an_unborn_repository();
    let hooks = dir.path().join(".git/hooks");
    std::fs::create_dir_all(&hooks).unwrap();
    std::fs::write(hooks.join("pre-commit"), "#!/bin/sh\nexit 1\n").unwrap();
    // When
    let outcome = git(
        dir.path(),
        &[
            "-c",
            "core.hooksPath=/dev/null",
            "commit",
            "--allow-empty",
            "-q",
            "-m",
            "x",
        ],
    );
    // Then
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
}

#[test]
fn a_dot_slash_path_after_a_revision_is_relative_to_the_working_directory() {
    // Given
    let dir = an_unborn_repository();
    std::fs::create_dir_all(dir.path().join("sub")).unwrap();
    std::fs::write(dir.path().join("sub/a.txt"), "one\n").unwrap();
    git(dir.path(), &["add", "sub/a.txt"]);
    git(dir.path(), &["commit", "-q", "-m", "first"]);
    // When
    let outcome = git(&dir.path().join("sub"), &["show", "HEAD:./a.txt"]);
    let outside = git(&dir.path().join("sub"), &["show", "HEAD:../sub/a.txt"]);
    // Then
    assert_eq!(outcome.code, 0, "{}", outcome.stderr);
    assert_eq!(outcome.stdout, "one\n");
    assert_eq!(outside.stdout, "one\n");
}

#[test]
fn an_exclude_from_file_hides_the_paths_it_names_from_the_untracked_listing() {
    // Given
    let dir = an_unborn_repository();
    std::fs::write(dir.path().join("kept.txt"), "k\n").unwrap();
    std::fs::write(dir.path().join("hidden.log"), "h\n").unwrap();
    std::fs::write(dir.path().join("private-ignores"), "*.log\n").unwrap();
    // When
    let listing = git(
        dir.path(),
        &[
            "ls-files",
            "--cached",
            "--others",
            "--exclude-standard",
            "-z",
            "--exclude-from",
            "private-ignores",
        ],
    );
    // Then
    assert_eq!(listing.code, 0, "{}", listing.stderr);
    assert_eq!(listing.stdout, "kept.txt\0private-ignores\0");
}

#[test]
fn status_asked_for_renames_shows_a_staged_move_as_a_rename() {
    // Given
    let dir = an_unborn_repository();
    std::fs::write(dir.path().join("a.txt"), "one\ntwo\nthree\n").unwrap();
    git(dir.path(), &["add", "a.txt"]);
    git(dir.path(), &["commit", "-q", "-m", "first"]);
    std::fs::create_dir_all(dir.path().join("sub")).unwrap();
    git(dir.path(), &["mv", "a.txt", "sub/a.txt"]);
    // When
    let status = git(dir.path(), &["status", "--short", "--renames"]);
    // Then
    assert_eq!(status.code, 0, "{}", status.stderr);
    assert_eq!(status.stdout, "R  a.txt -> sub/a.txt\n");
}

/// One git moves a ref while another lists the refs, as a daemon and its test do: git writes a ref
/// through `<ref>.lock`, which no listing takes for a ref.
#[test]
fn listing_refs_while_another_git_moves_one_never_meets_a_half_written_ref() {
    // Given
    let dir = a_repository_with_one_commit();
    git(dir.path(), &["update-ref", "refs/tddy/wip", "HEAD"]);
    let root = dir.path().to_path_buf();
    let moving = std::thread::spawn(move || {
        for _ in 0..MOVES_OF_THE_REF {
            git(&root, &["update-ref", "refs/tddy/wip", "HEAD"]);
        }
    });

    // When
    let mut listings = Vec::new();
    while !moving.is_finished() {
        listings.push(git(
            dir.path(),
            &["for-each-ref", "--format=%(refname)", "refs/tddy/"],
        ));
    }
    moving.join().unwrap();

    // Then
    let wrong = listings
        .iter()
        .find(|listing| listing.code != 0 || listing.stdout != "refs/tddy/wip\n");
    assert!(
        wrong.is_none(),
        "one of {} listings answered {:?}, stderr {:?}",
        listings.len(),
        wrong.map(|listing| &listing.stdout),
        wrong.map(|listing| &listing.stderr)
    );
}
