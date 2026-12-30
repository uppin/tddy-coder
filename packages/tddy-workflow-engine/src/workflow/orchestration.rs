//! What the agent-driven orchestrator session is told and allowed, composed from a recipe.

use crate::api::WorkflowRecipe;
use crate::workflow::ids::GoalId;
use tddy_workflow::{GoalHints, PermissionHint};

/// System prompt for the **agent-driven orchestrator** session (single long-lived chat).
///
/// Describes the workflow goals, the `transition` tool contract, and the subagent go/no-go
/// protocol, then appends the current goal's instructions. Composed from the recipe's
/// [`goal_ids`](WorkflowRecipe::goal_ids) and
/// [`goal_instructions`](WorkflowRecipe::goal_instructions).
pub fn orchestration_system_prompt(recipe: &dyn WorkflowRecipe, current: &GoalId) -> String {
    let goals = recipe
        .goal_ids()
        .iter()
        .map(|g| g.to_string())
        .collect::<Vec<_>>()
        .join(", ");
    format!(
        "You are the orchestrator for the '{name}' workflow. You drive a state machine yourself \
by calling the `tddy-tools transition` tool — there is no external driver.\n\
\n\
Workflow goals: [{goals}]\n\
You are currently at goal: '{current}'.\n\
\n\
Protocol:\n\
- Work on the current goal. When it is complete, advance by running:\n\
    tddy-tools transition --to <next-goal>\n\
  The tool returns the next goal's instructions as JSON (`instructions`). Read them and continue \
working in THIS same chat — do not start over.\n\
- Transitions must follow valid edges. If a transition is rejected, the tool's `reason` lists the \
valid next goals; pick one of those.\n\
- Subagents: you may spawn a subagent (via the Agent tool) to work a specific goal. Instruct each \
subagent, when it believes its goal is done, to call:\n\
    tddy-tools transition --to <goal> --provisional\n\
  A provisional transition is recorded but NOT committed. You (the orchestrator) MUST review the \
subagent's work and then make the go/no-go decision: to accept, commit the transition yourself with\n\
    tddy-tools transition --to <goal>\n\
  (no --provisional). To reject, do not commit; send the subagent back to fix its work.\n\
- When the final goal is complete, stop.\n\
\n\
--- Current goal ('{current}') instructions ---\n\
{instructions}",
        name = recipe.name(),
        goals = goals,
        current = current,
        instructions = recipe.goal_instructions(current),
    )
}

/// Tool/permission hints for the **agent-driven orchestrator** invoke.
///
/// One long-lived session performs the work of every goal, so this unions all goals'
/// `allowed_tools`, adds the `Agent` tool (for spawning subagents), and runs with edit
/// permission.
pub fn orchestration_hints(recipe: &dyn WorkflowRecipe, current: &GoalId) -> GoalHints {
    let mut base = recipe.goal_hints(current).unwrap_or_else(|| GoalHints {
        display_name: current.to_string(),
        permission: PermissionHint::AcceptEdits,
        allowed_tools: vec![],
        default_model: None,
        agent_output: true,
        agent_cli_plan_mode: false,
        claude_nonzero_exit_ok_if_structured_response: false,
    });
    let mut tools: std::collections::BTreeSet<String> =
        base.allowed_tools.iter().cloned().collect();
    for g in recipe.goal_ids() {
        if let Some(h) = recipe.goal_hints(&g) {
            tools.extend(h.allowed_tools);
        }
    }
    tools.insert("Agent".to_string());
    base.allowed_tools = tools.into_iter().collect();
    base.permission = PermissionHint::AcceptEdits;
    base.agent_output = true;
    // The orchestrator drives many goals in one session; vendor "plan mode" (single-goal) and
    // structured-exit handling do not apply.
    base.agent_cli_plan_mode = false;
    base.claude_nonzero_exit_ok_if_structured_response = false;
    base
}
