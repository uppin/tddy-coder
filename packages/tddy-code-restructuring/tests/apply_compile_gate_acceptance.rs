//! An apply is judged by whether the tree it leaves behind compiles.
//!
//! Plan 10 of the lifecycle destructure reported "applied 6 of 6" over a crate with seven `E0308`s.
//! An operation the engine accepts can still leave source the compiler rejects — an assist's output
//! it could not see through, a file a move left behind — so `apply` ends with `cargo check
//! --all-targets` over every package it touched, and a tree that does not compile is a failed run.
//! A tree that did not compile *before* the plan is refused up front, because afterwards the two
//! could not be told apart.
//!
//! Driven through the library's `apply`, with a test-binary move: the engine authors it without
//! asking the server anything, and it can leave a binary that no longer compiles.

mod harness;

use harness::{
    a_workspace_whose_test_binary_reads_a_file_beside_it,
    a_workspace_whose_test_binary_reads_a_file_beside_it_and_carries_an_unused_import,
    a_workspace_whose_test_binary_stands_alone, applying_a_move_of_the_test_binary,
    moving_the_test_binary, DESTINATION_LIB, ORIGIN_LIB,
};
use tddy_code_restructuring::runner::RunSummary;

#[tokio::test(flavor = "multi_thread")]
async fn fails_an_apply_that_leaves_a_tree_the_compiler_rejects() {
    // Given
    let workspace = a_workspace_whose_test_binary_reads_a_file_beside_it();

    // When
    let refusal = applying_a_move_of_the_test_binary(&workspace)
        .await
        .expect_err("an apply whose result does not compile is a failed run");

    // Then
    assert!(
        refusal.starts_with(
            "1 of 1 operation(s) were applied, and the tree no longer compiles: `cargo check \
             --all-targets -p destination -p origin` fails."
        ),
        "the refusal does not say the applied tree fails to compile:\n{refusal}"
    );
    // rustc's own wording, quoted from the check; its exact text is the toolchain's, not ours.
    assert!(
        refusal.contains("couldn't read"),
        "the refusal does not carry the compiler's error:\n{refusal}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn says_a_failed_apply_was_undone_and_leaves_none_of_its_edits() {
    // Given
    let workspace = a_workspace_whose_test_binary_reads_a_file_beside_it();

    // When
    let refusal = applying_a_move_of_the_test_binary(&workspace)
        .await
        .expect_err("an apply whose result does not compile is a failed run");

    // Then
    assert!(
        refusal.starts_with("1 of 1 operation(s) were applied, and the tree no longer compiles"),
        "the apply failed, but not because the tree it left does not compile:\n{refusal}"
    );
    assert!(
        refusal.contains("The run was undone: every file it wrote is as it was"),
        "the refusal does not say the run was undone:\n{refusal}"
    );
    assert!(
        !workspace.holds("crates/destination/tests/golden.rs"),
        "an edit of the failed apply was left on disk"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn reports_an_apply_whose_tree_still_compiles_as_the_success_it_is() {
    // Given
    let workspace = a_workspace_whose_test_binary_stands_alone();

    // When
    let summary = applying_a_move_of_the_test_binary(&workspace).await;

    // Then
    assert_eq!(
        summary,
        Ok(RunSummary {
            applied: 1,
            total: 1,
            stopped_early: false,
        })
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn refuses_to_apply_to_a_tree_that_did_not_compile_before_the_plan() {
    // Given
    let workspace = a_workspace_whose_test_binary_stands_alone();
    workspace.rewriting(ORIGIN_LIB, "pub fn level() -> u32 {\n    \"two\"\n}\n");

    // When
    let refusal = applying_a_move_of_the_test_binary(&workspace)
        .await
        .expect_err("an apply to a tree that does not compile is refused");

    // Then
    assert!(
        refusal.starts_with(
            "the tree does not compile before the plan runs: `cargo check --all-targets -p \
             destination -p origin` fails, so a failure after it could not be told from one the \
             plan caused. Nothing was written."
        ),
        "the refusal does not say the tree was already broken:\n{refusal}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn writes_nothing_to_a_tree_that_did_not_compile_before_the_plan() {
    // Given
    let workspace = a_workspace_whose_test_binary_stands_alone();
    workspace.rewriting(ORIGIN_LIB, "pub fn level() -> u32 {\n    \"two\"\n}\n");

    // When
    let _refusal = applying_a_move_of_the_test_binary(&workspace).await;

    // Then
    assert!(
        workspace.holds("crates/origin/tests/golden.rs"),
        "the plan was applied to a tree that did not compile"
    );
    assert!(
        !workspace.holds(".restructure"),
        "the refusal says nothing was written, but the run's state directory was"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_failed_apply_says_the_tidy_did_not_run_and_how_many_unused_imports_it_left() {
    // Given a test binary whose move leaves a tree that does not compile, and an unused import
    let workspace =
        a_workspace_whose_test_binary_reads_a_file_beside_it_and_carries_an_unused_import();

    // When it is moved by an apply
    let refusal = applying_a_move_of_the_test_binary(&workspace)
        .await
        .expect_err("an apply whose result does not compile is a failed run");

    // Then the refusal says the tidy did not run, and counts what it left
    assert!(
        refusal.contains(
            "the tidy did not run, so the written files were neither tidied nor formatted; the \
             failing check reported 1 `unused import` warning(s) in them"
        ),
        "the refusal does not say the tidy was skipped:\n{refusal}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn a_successful_apply_says_nothing_about_a_skipped_tidy() {
    // Given a test binary that compiles wherever it lands
    let workspace = a_workspace_whose_test_binary_stands_alone();

    // When it is moved by an apply
    let (summary, said) = moving_the_test_binary(&workspace, false).await;

    // Then the run succeeds and no line speaks of a tidy that did not run
    assert_eq!(
        (
            summary,
            said.iter()
                .any(|line| line.contains("the tidy did not run"))
        ),
        (
            Ok(RunSummary {
                applied: 1,
                total: 1,
                stopped_early: false,
            }),
            false
        )
    );
}

/// `#reshape` 9/19: a move writes into its destination, so a destination that was already broken
/// is refused up front — not reported afterwards as damage the plan did.
#[tokio::test(flavor = "multi_thread")]
async fn refuses_to_apply_a_move_whose_destination_did_not_compile_before_the_plan() {
    // Given a test-binary move whose destination crate does not compile
    let workspace = a_workspace_whose_test_binary_stands_alone();
    workspace.rewriting(DESTINATION_LIB, "pub fn level() -> u32 {\n    \"two\"\n}\n");

    // When it is applied
    let refusal = applying_a_move_of_the_test_binary(&workspace)
        .await
        .expect_err("an apply into a destination that does not compile is refused");

    // Then the baseline refusal checked the destination beside the origin
    assert!(
        refusal.starts_with(
            "the tree does not compile before the plan runs: `cargo check --all-targets -p \
             destination -p origin` fails"
        ),
        "the baseline did not check the destination:\n{refusal}"
    );
}

#[tokio::test(flavor = "multi_thread")]
async fn writes_nothing_when_the_destination_did_not_compile_before_the_plan() {
    // Given a test-binary move whose destination crate does not compile
    let workspace = a_workspace_whose_test_binary_stands_alone();
    workspace.rewriting(DESTINATION_LIB, "pub fn level() -> u32 {\n    \"two\"\n}\n");

    // When it is applied
    let _refusal = applying_a_move_of_the_test_binary(&workspace).await;

    // Then the test binary has not moved and the run wrote no state
    assert!(
        workspace.holds("crates/origin/tests/golden.rs"),
        "the plan was applied into a destination that did not compile"
    );
    assert!(
        !workspace.holds(".restructure"),
        "the refusal says nothing was written, but the run's state directory was"
    );
}
