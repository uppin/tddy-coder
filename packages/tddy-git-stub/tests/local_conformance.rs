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

#[test]
fn init_creates_each_kind_of_repository_like_git() {
    // Given
    let steps = scenario("init_variants");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("init_variants"));
}

#[test]
fn rev_parse_answers_revisions_and_locations_like_git() {
    // Given
    let steps = scenario("rev_parse_forms");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("rev_parse_forms"));
}

#[test]
fn config_reads_and_writes_the_repository_file_like_git() {
    // Given
    let steps = scenario("config_forms");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("config_forms"));
}

#[test]
fn a_plain_commit_prints_its_line_diffstat_and_mode_lines_like_git() {
    // Given
    let steps = scenario("commit_output");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("commit_output"));
}

#[test]
fn porcelain_status_reports_every_state_of_a_file_like_git() {
    // Given
    let steps = scenario("status_porcelain");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("status_porcelain"));
}

#[test]
fn the_long_status_words_every_state_like_git() {
    // Given
    let steps = scenario("status_long");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("status_long"));
}

#[test]
fn gitignore_rules_hide_and_show_paths_like_git() {
    // Given
    let steps = scenario("ignore_rules");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("ignore_rules"));
}

#[test]
fn branch_lists_creates_renames_and_deletes_like_git() {
    // Given
    let steps = scenario("branch_forms");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("branch_forms"));
}

#[test]
fn checkout_and_switch_move_head_and_carry_changes_like_git() {
    // Given
    let steps = scenario("checkout_switch");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("checkout_switch"));
}

#[test]
fn linked_worktrees_are_added_listed_and_removed_like_git() {
    // Given
    let steps = scenario("worktree_forms");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("worktree_forms"));
}

#[test]
fn log_and_show_lay_out_history_like_git() {
    // Given
    let steps = scenario("log_forms");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("log_forms"));
}

#[test]
fn packed_refs_stay_readable_like_git() {
    // Given
    let steps = scenario("packed_refs");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("packed_refs"));
}

#[test]
fn log_follow_tracks_a_file_through_its_rename_like_git() {
    // Given
    let steps = scenario("log_follow");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("log_follow"));
}

#[test]
fn plumbing_reads_objects_refs_and_the_index_like_git() {
    // Given
    let steps = scenario("plumbing_objects");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("plumbing_objects"));
}

#[test]
fn reset_clean_mv_and_rm_change_the_tree_like_git() {
    // Given
    let steps = scenario("reset_clean_mv_rm");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("reset_clean_mv_rm"));
}

#[test]
fn the_calls_the_workspace_tests_make_answer_like_git() {
    // Given
    let steps = scenario("client_flow");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("client_flow"));
}

#[test]
fn intent_to_add_and_error_unmatch_answer_like_git() {
    // Given
    let steps = scenario("intent_to_add");
    // When
    let transcript = stub_transcript(&steps);
    // Then
    assert_eq!(transcript, golden("intent_to_add"));
}
