//! The stub answers the merge, rebase and stash contract exactly as real git did when the goldens
//! were recorded (`record-goldens.sh`), conflict markers included.

mod support;

use pretty_assertions::assert_eq;
use support::{golden, scenario, stub_git, stub_transcript, FIXED_IDENTITY};

#[test]
fn merges_a_conflict_an_aborted_rebase_and_the_stash_stack_match_git() {
    // Given
    let steps = scenario("merges");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("merges"));
}

#[test]
fn rebasing_an_add_add_conflict_reports_unmerged_path_and_aborts_cleanly() {
    let dir = tempfile::tempdir().unwrap();
    let run = |args: &[&str]| stub_git(dir.path(), FIXED_IDENTITY, args);
    assert_eq!(run(&["init", "-q", "-b", "main"]).code, 0);
    assert_eq!(
        run(&["commit", "-q", "--allow-empty", "-m", "base"]).code,
        0
    );
    assert_eq!(run(&["checkout", "-q", "-b", "feat"]).code, 0);
    std::fs::write(dir.path().join("shared.txt"), "ours\n").unwrap();
    assert_eq!(run(&["add", "shared.txt"]).code, 0);
    assert_eq!(run(&["commit", "-q", "-m", "feat"]).code, 0);
    assert_eq!(run(&["checkout", "-q", "main"]).code, 0);
    std::fs::write(dir.path().join("shared.txt"), "theirs\n").unwrap();
    assert_eq!(run(&["add", "shared.txt"]).code, 0);
    assert_eq!(run(&["commit", "-q", "-m", "main"]).code, 0);
    assert_eq!(run(&["checkout", "-q", "feat"]).code, 0);

    // When
    let rebase = run(&["rebase", "main"]);

    // Then
    assert_ne!(rebase.code, 0, "add/add rebase must conflict");
    let unmerged = run(&["diff", "--name-only", "--diff-filter=U"]);
    assert_eq!(unmerged.code, 0);
    assert_eq!(unmerged.stdout.trim(), "shared.txt");
    assert_eq!(run(&["rebase", "--abort"]).code, 0);
    assert_eq!(
        std::fs::read_to_string(dir.path().join("shared.txt")).unwrap(),
        "ours\n"
    );
}
