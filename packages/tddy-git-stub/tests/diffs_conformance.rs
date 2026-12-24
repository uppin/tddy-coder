//! The stub answers the diff, patch, ignore-rule and history-query contract exactly as real git did
//! when the goldens were recorded (`record-goldens.sh`).

mod support;

use pretty_assertions::assert_eq;
use support::{golden, scenario, stub_transcript};

#[test]
fn a_branch_change_diffs_applies_and_counts_like_git() {
    // Given
    let steps = scenario("diffs");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("diffs"));
}

#[test]
fn a_rename_diff_pairs_the_move_like_git() {
    // Given
    let steps = scenario("diff_rename");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("diff_rename"));
}

#[test]
fn a_relative_diff_limits_and_strips_like_git() {
    // Given
    let steps = scenario("diff_relative");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("diff_relative"));
}
