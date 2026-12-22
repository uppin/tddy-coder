//! The stub answers the merge, rebase and stash contract exactly as real git did when the goldens
//! were recorded (`record-goldens.sh`), conflict markers included.

mod support;

use pretty_assertions::assert_eq;
use support::{golden, scenario, stub_transcript};

#[test]
fn merges_a_conflict_an_aborted_rebase_and_the_stash_stack_match_git() {
    // Given
    let steps = scenario("merges");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("merges"));
}
