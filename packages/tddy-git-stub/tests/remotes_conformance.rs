//! The stub answers the local-path remote contract exactly as real git did when the goldens were
//! recorded (`record-goldens.sh`).

mod support;

use pretty_assertions::assert_eq;
use support::{golden, scenario, stub_transcript};

#[test]
fn pushing_to_a_bare_remote_then_cloning_and_fetching_it_matches_git() {
    // Given
    let steps = scenario("remotes");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("remotes"));
}

#[test]
fn a_worktree_cut_from_a_remote_branch_tracks_it_like_git_does() {
    // Given
    let steps = scenario("worktree_tracking");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("worktree_tracking"));
}
