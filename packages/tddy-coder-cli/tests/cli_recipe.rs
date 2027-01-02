//! Acceptance tests: `--recipe tdd|bugfix` and config resolution (bugfix workflow recipe PRD).

use tddy_coder::{RunGit, WorkflowRecipeResolver};
use tddy_core::workflow::ids::WorkflowState;

/// The stub git program, with a plumbing that resolving a recipe never reaches.
fn run_git() -> RunGit {
    RunGit {
        program: tddy_workspace_bins::git_stub::git_program(),
        plumbing: tddy_git_testing::no_git_plumbing(),
        recipes: std::sync::Arc::new(tddy_workflow_recipes::recipe_resolve::RecipeManifests {
            worktrees: tddy_core::git_session_worktree_setup,
        }),
        reports: std::sync::Arc::new(tddy_workflow_recipes::goal_reports::ParsedGoalReports),
    }
}

#[test]
fn resolver_matches_exported_function() {
    let a = tddy_workflow_recipes::resolve_workflow_recipe_from_cli_name(
        &tddy_workspace_bins::git_stub::git_program(),
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        "tdd",
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    )
    .expect("tdd");
    let b = WorkflowRecipeResolver::from_cli_name(&run_git(), &tddy_fs_testing::disk_fs(), "tdd")
        .expect("tdd via resolver");
    assert_eq!(a.name(), b.name());
}

/// CLI/config must resolve `bugfix` to BugfixRecipe (`name` = bugfix).
#[test]
fn cli_recipe_bugfix_selects_bugfix_recipe() {
    // When
    let r =
        WorkflowRecipeResolver::from_cli_name(&run_git(), &tddy_fs_testing::disk_fs(), "bugfix")
            .expect("resolve bugfix recipe");

    // Then
    assert_eq!(r.name(), "bugfix");
}

/// Acceptance: bugfix recipe starts at `interview`, then `analyze` / `reproduce`.
#[test]
fn cli_recipe_bugfix_start_goal_is_interview() {
    // When
    let r =
        WorkflowRecipeResolver::from_cli_name(&run_git(), &tddy_fs_testing::disk_fs(), "bugfix")
            .expect("resolve bugfix recipe");

    // Then
    assert_eq!(r.start_goal().as_str(), "interview");
    assert_eq!(r.plan_refinement_goal().as_str(), "analyze");
    assert_eq!(
        r.status_for_state(&WorkflowState::new("Analyzing")),
        "Analyzing",
        "CLI/presenter must agree on analyzing status label"
    );
    assert_eq!(
        r.status_for_state(&WorkflowState::new("Interviewing")),
        "Interviewing",
        "bugfix interview phase exposes Interviewing status"
    );
}

/// CLI default `tdd` uses **interview** as the first workflow goal (then **plan**).
#[test]
fn cli_recipe_tdd_defaults_match_legacy() {
    // When
    let r = WorkflowRecipeResolver::from_cli_name(&run_git(), &tddy_fs_testing::disk_fs(), "tdd")
        .expect("resolve tdd recipe");

    // Then
    assert_eq!(r.name(), "tdd");
    assert_eq!(r.start_goal().as_str(), "interview");
}

/// `--recipe grill-me` resolves to GrillMeRecipe (`grill-me` name, `grill` start goal).
#[test]
fn cli_recipe_grill_me_selects_grill_me_recipe() {
    // When
    let r =
        WorkflowRecipeResolver::from_cli_name(&run_git(), &tddy_fs_testing::disk_fs(), "grill-me")
            .expect("resolve grill-me recipe");

    // Then
    assert_eq!(r.name(), "grill-me");
    assert_eq!(r.start_goal().as_str(), "grill");
}

/// `--recipe review` resolves to ReviewRecipe (`review` name).
#[test]
fn cli_recipe_review_selects_review_recipe() {
    // When
    let r =
        WorkflowRecipeResolver::from_cli_name(&run_git(), &tddy_fs_testing::disk_fs(), "review")
            .expect("resolve review recipe");

    // Then
    assert_eq!(r.name(), "review");
    assert_eq!(
        r.start_goal().as_str(),
        "inspect",
        "review workflow starts at inspect (branch diff + elicitation)"
    );
    assert_eq!(
        r.plan_refinement_goal().as_str(),
        "branch-review",
        "after inspect, structured submit step is branch-review → review.md"
    );
}
