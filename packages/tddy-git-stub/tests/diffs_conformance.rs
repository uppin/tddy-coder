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
