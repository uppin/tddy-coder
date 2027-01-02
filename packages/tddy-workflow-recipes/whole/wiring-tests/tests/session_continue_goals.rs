//! Which goal a continued session starts at, over the TDD and bugfix recipes.

use std::sync::Arc;
use tddy_core::changeset::{Changeset, StateTransition};
use tddy_core::start_goal_for_session_continue;
use tddy_core::workflow::ids::WorkflowState;
use tddy_core::{GoalId, WorkflowRecipe};
use tddy_workflow_recipes::{BugfixRecipe, TddRecipe};

fn failed_after_green_implementing_tdd() -> Changeset {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("Failed");
    cs.state.history = vec![
        StateTransition {
            state: WorkflowState::new("RedTestsReady"),
            at: "t1".into(),
        },
        StateTransition {
            state: WorkflowState::new("GreenImplementing"),
            at: "t2".into(),
        },
        StateTransition {
            state: WorkflowState::new("Failed"),
            at: "t3".into(),
        },
    ];
    cs
}

#[test]
fn tdd_failed_after_green_implementing_resumes_green() {
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g =
        start_goal_for_session_continue(recipe.as_ref(), &failed_after_green_implementing_tdd());
    assert_eq!(g, GoalId::new("green"));
}

#[test]
fn tdd_failed_empty_history_falls_back_to_start_goal() {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("Failed");
    cs.state.history.clear();
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
    assert_eq!(g, GoalId::new("interview"));
}

/// `Planning` immediately before `Failed` (e.g. full workflow restarted plan) must not hide
/// an earlier `GreenImplementing` when choosing the resume goal.
#[test]
fn tdd_failed_skips_trailing_planning_for_earlier_green_implementing() {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("Failed");
    cs.state.history = vec![
        StateTransition {
            state: WorkflowState::new("RedTestsReady"),
            at: "t1".into(),
        },
        StateTransition {
            state: WorkflowState::new("GreenImplementing"),
            at: "t2".into(),
        },
        StateTransition {
            state: WorkflowState::new("Planning"),
            at: "t3".into(),
        },
        StateTransition {
            state: WorkflowState::new("Failed"),
            at: "t4".into(),
        },
    ];
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
    assert_eq!(g, GoalId::new("green"));
}

#[test]
fn tdd_failed_skips_trailing_planning_for_earlier_planned() {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("Failed");
    cs.state.history = vec![
        StateTransition {
            state: WorkflowState::new("Planned"),
            at: "t1".into(),
        },
        StateTransition {
            state: WorkflowState::new("Planning"),
            at: "t2".into(),
        },
        StateTransition {
            state: WorkflowState::new("Failed"),
            at: "t3".into(),
        },
    ];
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
    assert_eq!(g, GoalId::new("acceptance-tests"));
}

/// Manual `changeset.yaml` edits often append the right `history` tail but leave `current`
/// stale (e.g. still `Planning`). Resume must not use `next_goal_for_state(current)` in that case.
#[test]
fn tdd_history_tail_failed_resumes_green_even_when_current_stale_planning() {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("Planning");
    cs.state.history = vec![
        StateTransition {
            state: WorkflowState::new("RedTestsReady"),
            at: "t1".into(),
        },
        StateTransition {
            state: WorkflowState::new("GreenImplementing"),
            at: "t2".into(),
        },
        StateTransition {
            state: WorkflowState::new("Failed"),
            at: "t3".into(),
        },
    ];
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
    assert_eq!(g, GoalId::new("green"));
}

#[test]
fn tdd_green_implementing_not_failed_uses_next_goal() {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("GreenImplementing");
    cs.state.history.push(StateTransition {
        state: WorkflowState::new("GreenImplementing"),
        at: "t".into(),
    });
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
    assert_eq!(g, GoalId::new("green"));
}

#[test]
fn bugfix_failed_after_reproducing_resumes_reproduce() {
    let mut cs = Changeset::default();
    cs.state.current = WorkflowState::new("Failed");
    cs.state.history = vec![
        StateTransition {
            state: WorkflowState::new("Reproducing"),
            at: "t1".into(),
        },
        StateTransition {
            state: WorkflowState::new("Failed"),
            at: "t2".into(),
        },
    ];
    let recipe: Arc<dyn WorkflowRecipe> = Arc::new(BugfixRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        std::sync::Arc::new(tddy_fs_testing::DiskFs),
    ));
    let g = start_goal_for_session_continue(recipe.as_ref(), &cs);
    assert_eq!(g, GoalId::new("reproduce"));
}
