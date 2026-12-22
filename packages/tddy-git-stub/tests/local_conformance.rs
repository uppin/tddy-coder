//! The stub answers the local-repository contract exactly as real git did when the goldens were
//! recorded (`record-goldens.sh`).

mod support;

use pretty_assertions::assert_eq;
use support::{golden, scenario, stub_transcript};

#[test]
fn a_fresh_repository_reports_its_root_head_and_a_clean_status() {
    // Given
    let steps = scenario("init_and_status");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("init_and_status"));
}

#[test]
fn a_commit_has_the_same_id_tree_and_log_as_in_git() {
    // Given
    let steps = scenario("commit_and_log");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("commit_and_log"));
}

#[test]
fn a_branch_checked_out_in_a_second_worktree_is_listed_like_git_lists_it() {
    // Given
    let steps = scenario("branch_and_worktree");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("branch_and_worktree"));
}
