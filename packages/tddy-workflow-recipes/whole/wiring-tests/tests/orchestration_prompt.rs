//! The single-session orchestration prompt the engine writes for a real recipe.

use tddy_core::workflow::ids::GoalId;
use tddy_core::workflow::orchestration::orchestration_system_prompt;
use tddy_core::workflow::recipe::WorkflowRecipe;
use tddy_workflow_recipes::TddRecipe;

/// The agent-driven orchestration prompt must describe the transition tool, the subagent
/// go/no-go protocol (`--provisional`), list the goals, and embed the current goal's
/// instructions — this is how the single-session agent knows how to drive the workflow.
#[test]
fn orchestration_system_prompt_describes_transition_and_subagent_protocol() {
    // Given
    let r = TddRecipe::new(
        tddy_core::git_session_worktree_setup(
            tddy_workspace_bins::git_stub::git_program(),
            tddy_git_testing::no_git_plumbing(),
            tddy_fs_testing::disk_fs(),
        ),
        tddy_fs_testing::disk_fs(),
    );
    let current = GoalId::new("interview");

    // When
    let prompt = orchestration_system_prompt(&r, &current);

    // Then
    assert!(prompt.contains("tddy-tools transition"), "prompt: {prompt}");
    assert!(prompt.contains("--provisional"), "prompt: {prompt}");
    assert!(prompt.contains("go/no-go"), "prompt: {prompt}");
    assert!(prompt.contains("red"), "goals list should include red");
    assert!(prompt.contains("green"), "goals list should include green");
    // Embeds the current goal's instructions (same as goal_instructions).
    assert!(
        prompt.contains(&r.goal_instructions(&current)),
        "orchestration prompt must embed current goal instructions"
    );
}
