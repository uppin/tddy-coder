//! PRD acceptance: **`merge-pr`** resolver, graph ordering, submit policy, and GitHub vs degraded behavior contracts.
//!
//! These tests fail until `MergePrRecipe` is registered, `approval_policy` lists **`merge-pr`**, and the
//! graph exposes **`analyze` → `sync-main` → `finalize` → `end`** (read-only analysis, then worktree sync, then finalize).

use std::collections::BTreeSet;
use std::sync::Arc;

use tddy_core::backend::StubBackend;
use tddy_core::workflow::context::Context;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::GoalId;
use tddy_workflow_recipes::approval_policy;
use tddy_workflow_recipes::unknown_workflow_recipe_error;
use tddy_workflow_recipes::workflow_recipe_and_manifest_from_cli_name;

/// Graph / goal ids (PRD: analyze feasibility read-only, then sync with **`main`** in worktree, then finalize).
pub const TASK_ANALYZE: &str = "analyze";
pub const TASK_SYNC_MAIN: &str = "sync-main";
pub const TASK_FINALIZE: &str = "finalize";

#[test]
fn merge_pr_recipe_registers_with_resolver() {
    // When
    let names = approval_policy::supported_workflow_recipe_cli_names();
    let err = unknown_workflow_recipe_error("totally-unknown-merge-pr");
    let (merge_pr, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "merge-pr",
        tddy_fs_testing::disk_fs(),
    )
    .expect("merge-pr must resolve");
    let (tdd, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "tdd",
        tddy_fs_testing::disk_fs(),
    )
    .expect("tdd must resolve");

    // Then
    assert!(
        names.contains(&"merge-pr"),
        "F5: supported_workflow_recipe_cli_names must include merge-pr; got {:?}",
        names
    );
    assert!(
        err.contains("\"merge-pr\""),
        "unknown_workflow_recipe_error must list merge-pr among expected names: {}",
        err
    );
    assert_eq!(merge_pr.name(), "merge-pr");
    assert_eq!(tdd.name(), "tdd");
    assert_ne!(
        merge_pr.name(),
        tdd.name(),
        "merge-pr and tdd must be distinct recipes (distinct WorkflowRecipe identities)"
    );
    assert!(
        workflow_recipe_and_manifest_from_cli_name(
            &tddy_workspace_bins::git_stub::git_program(),
            tddy_core::git_session_worktree_setup(
                tddy_workspace_bins::git_stub::git_program(),
                tddy_git_testing::no_git_plumbing(),
                tddy_fs_testing::disk_fs()
            ),
            "garbage-merge-pr-name",
            tddy_fs_testing::disk_fs()
        )
        .is_err(),
        "unknown CLI names must not resolve"
    );
}

#[test]
fn merge_pr_graph_has_ordered_goals() {
    // Given
    let (recipe, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "merge-pr",
        tddy_fs_testing::disk_fs(),
    )
    .expect("merge-pr must resolve");
    let backend = Arc::new(StubBackend::new());
    let graph = recipe.build_graph(
        backend,
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_core::workflow::goal_tasks::EngineGoalTasks),
    );
    let ctx = Context::new();

    // Then
    assert_eq!(
        graph.id, "merge_pr_workflow",
        "merge-pr graph id must be stable for telemetry / debugging"
    );

    let ids: BTreeSet<String> = graph.task_ids().cloned().collect();
    assert!(
        ids.contains(TASK_ANALYZE),
        "graph must include analyze; got {:?}",
        ids
    );
    assert!(
        ids.contains(TASK_SYNC_MAIN),
        "graph must include sync-main; got {:?}",
        ids
    );
    assert!(
        ids.contains(TASK_FINALIZE),
        "graph must include finalize; got {:?}",
        ids
    );
    assert!(ids.contains("end"), "graph must include end; got {:?}", ids);

    assert_eq!(
        graph.next_task_id(TASK_ANALYZE, &ctx),
        Some(TASK_SYNC_MAIN.to_string()),
        "analyze must run before sync-main (read-only feasibility check before worktree merge)"
    );
    assert_eq!(
        graph.next_task_id(TASK_SYNC_MAIN, &ctx),
        Some(TASK_FINALIZE.to_string()),
        "sync-main must run before finalize (integrate main before push / optional GitHub merge)"
    );
    assert_eq!(
        graph.next_task_id(TASK_FINALIZE, &ctx),
        Some("end".to_string()),
        "finalize must precede workflow end"
    );

    assert_eq!(recipe.start_goal().as_str(), TASK_ANALYZE);
    assert_eq!(recipe.initial_state().as_str(), "Analyze");

    assert_eq!(
        recipe.next_goal_for_state(&WorkflowState::new("Init")),
        Some(GoalId::new(TASK_ANALYZE))
    );
    assert_eq!(
        recipe.next_goal_for_state(&WorkflowState::new("Analyze")),
        Some(GoalId::new(TASK_ANALYZE))
    );
    assert_eq!(
        recipe.next_goal_for_state(&WorkflowState::new("SyncMain")),
        Some(GoalId::new(TASK_SYNC_MAIN))
    );
    assert_eq!(
        recipe.next_goal_for_state(&WorkflowState::new("Finalize")),
        Some(GoalId::new(TASK_FINALIZE))
    );
}

/// PRD: without credentials the recipe completes git work + push only; GitHub merge is not invoked (no merge API goal before finalize).
#[test]
fn merge_pr_skips_github_when_no_token() {
    // Given
    let (recipe, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "merge-pr",
        tddy_fs_testing::disk_fs(),
    )
    .expect("merge-pr must resolve");

    // Then — no dedicated GitHub merge graph task; API merge is conditional inside finalize
    assert!(
        !recipe
            .goal_ids()
            .iter()
            .any(|g| g.as_str().contains("github") || g.as_str() == "merge-api"),
        "merge-pr must not expose a dedicated GitHub merge graph task; API merge is conditional inside finalize"
    );
    assert!(
        recipe.goal_requires_tddy_tools_submit(&GoalId::new(TASK_FINALIZE)),
        "finalize must require tddy-tools submit for merge-pr-report-style outcome"
    );
    assert!(
        !recipe.goal_requires_tddy_tools_submit(&GoalId::new(TASK_ANALYZE)),
        "analyze must allow completion without structured submit (read-only analysis)"
    );
    assert!(
        !recipe.goal_requires_tddy_tools_submit(&GoalId::new(TASK_SYNC_MAIN)),
        "sync-main must allow completion from agent output without structured submit"
    );
}

/// PRD: with token, GitHub merge runs after sync; graph still orders sync before finalize (REST merge happens in finalize implementation).
#[test]
fn merge_pr_merges_pr_when_token_present() {
    // Given
    let (recipe, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "merge-pr",
        tddy_fs_testing::disk_fs(),
    )
    .expect("merge-pr must resolve");
    let backend = Arc::new(StubBackend::new());
    let graph = recipe.build_graph(
        backend,
        tddy_fs_testing::disk_fs(),
        std::sync::Arc::new(tddy_core::workflow::goal_tasks::EngineGoalTasks),
    );
    let ctx = Context::new();

    // Then
    let goal_ids = recipe.goal_ids();
    let ids: Vec<&str> = goal_ids.iter().map(|g| g.as_str()).collect();
    assert_eq!(
        ids.first().copied(),
        Some(TASK_ANALYZE),
        "first recipe goal must be analyze"
    );
    assert!(
        ids.contains(&TASK_SYNC_MAIN),
        "recipe.goal_ids must include sync-main for worktree merge; got {:?}",
        ids
    );
    assert!(
        ids.contains(&TASK_FINALIZE),
        "recipe.goal_ids must include finalize for push + API outcome; got {:?}",
        ids
    );
    assert_eq!(
        graph.next_task_id(TASK_ANALYZE, &ctx),
        Some(TASK_SYNC_MAIN.to_string()),
        "sync-main must follow analyze (worktree created after read-only analysis)"
    );
    assert_eq!(
        graph.next_task_id(TASK_SYNC_MAIN, &ctx),
        Some(TASK_FINALIZE.to_string()),
        "GitHub merge (when implemented) must not run before sync-main completes"
    );
}

#[test]
fn merge_pr_sync_requires_session_worktree_for_conflict_hooks() {
    // Given
    let (recipe, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "merge-pr",
        tddy_fs_testing::disk_fs(),
    )
    .expect("merge-pr must resolve");

    // Then
    assert!(
        recipe.goal_requires_session_dir(&GoalId::new(TASK_ANALYZE)),
        "analyze must require a session dir"
    );
    assert!(
        recipe.goal_requires_session_dir(&GoalId::new(TASK_SYNC_MAIN)),
        "sync-main must require a session dir"
    );
    assert!(
        recipe.goal_requires_session_dir(&GoalId::new(TASK_FINALIZE)),
        "finalize must require a session dir"
    );
    assert!(
        recipe.goal_ids().iter().any(|g| g.as_str() == TASK_ANALYZE),
        "analyze goal must exist for read-only merge feasibility check"
    );
    assert!(
        recipe
            .goal_ids()
            .iter()
            .any(|g| g.as_str() == TASK_SYNC_MAIN),
        "sync-main goal must exist so conflict resolution can bind to it"
    );
}

/// PRD: analyze may emit a structured `worktree_suggestion` (directory basename) after read-only
/// analysis; `submit_key` must map to a dedicated goal id so `tddy-tools get-schema` and persistence
/// can target that shape before sync-main creates `.worktrees/<name>/`.
#[test]
fn merge_pr_analyze_submit_key_targets_dedicated_goal_for_worktree_suggestion() {
    // Given
    let (recipe, _) = workflow_recipe_and_manifest_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "merge-pr",
        tddy_fs_testing::disk_fs(),
    )
    .expect("merge-pr must resolve");

    // Then
    assert_eq!(
        recipe.submit_key(&GoalId::new(TASK_ANALYZE)).as_str(),
        "merge-pr-analyze",
        "submit_key(analyze) must be merge-pr-analyze so analyze can persist worktree_suggestion before sync-main"
    );
}
