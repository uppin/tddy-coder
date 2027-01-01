//! Graph builder for the `tdd-small` workflow recipe.
//!
//! Topology: `plan` → `red` → `green` → `post-green-review` → `refactor` → `update-docs` → `end`.
//! No standalone `acceptance-tests`, `demo`, or separate `evaluate` / `validate` tasks.

use std::sync::Arc;

use tddy_agent_backend_api::api::backend::CodingBackend;
use tddy_graph::graph::Graph;
use tddy_graph::graph::GraphBuilder;
use tddy_graph::task::EndTask;
use tddy_workflow::ids::GoalId;
use tddy_workflow_engine_api::api::{GoalTasks, WorkflowRecipe};

use crate::tdd::plan_task::PlanTask;

/// Build the `tdd-small` workflow graph.
pub fn build_tdd_small_workflow_graph(
    backend: Arc<dyn CodingBackend>,
    recipe: Arc<dyn WorkflowRecipe>,
    fs: Arc<dyn tddy_fs_contract::Fs>,
    tasks: Arc<dyn GoalTasks>,
) -> Graph {
    log::info!(
        "build_tdd_small_workflow_graph: wiring plan→red→green→post-green-review→refactor→update-docs→end"
    );
    let invoke = |goal: &str| {
        tasks.backend_invoke(
            goal,
            GoalId::new(goal),
            recipe.clone(),
            backend.clone(),
            fs.clone(),
        )
    };
    let plan = Arc::new(PlanTask::new(
        backend.clone(),
        recipe.clone(),
        fs.clone(),
        tasks.clone(),
    ));
    let red = invoke("red");
    let green = invoke("green");
    let post_green = invoke("post-green-review");
    let refactor = invoke("refactor");
    let update_docs = invoke("update-docs");
    let end = Arc::new(EndTask::new("end"));

    GraphBuilder::new("tdd_small_workflow")
        .add_task(plan)
        .add_task(red.clone())
        .add_task(green.clone())
        .add_task(post_green.clone())
        .add_task(refactor.clone())
        .add_task(update_docs.clone())
        .add_task(end)
        .add_edge("plan", "red")
        .add_edge("red", "green")
        .add_edge("green", "post-green-review")
        .add_edge("post-green-review", "refactor")
        .add_edge("refactor", "update-docs")
        .add_edge("update-docs", "end")
        .build()
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::sync::Arc;

    use crate::tdd_small::TddSmallRecipe;
    use crate::test_support::{ending_goal_tasks, uninvoked_backend, unused_worktree_setup};

    #[test]
    fn tdd_small_graph_task_count_matches_full_topology() {
        // Given
        let recipe: Arc<dyn WorkflowRecipe> = Arc::new(TddSmallRecipe::new(
            unused_worktree_setup(),
            tddy_fs_testing::disk_fs(),
        ));

        // When
        let g = build_tdd_small_workflow_graph(
            uninvoked_backend(),
            recipe,
            tddy_fs_testing::disk_fs(),
            ending_goal_tasks(),
        );

        // Then
        assert_eq!(
            g.task_ids().count(),
            7,
            "tdd-small graph must have seven tasks (plan through end)"
        );
    }
}
