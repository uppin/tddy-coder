//! A workflow recipe of one goal, and the recipes port over it: what a suite installs when its
//! managed session needs a recipe and asserts nothing about which.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::Arc;

use tddy_core::backend::CodingBackend;
use tddy_core::workflow::context::Context;
use tddy_core::workflow::graph::{Graph, GraphBuilder};
use tddy_core::workflow::hooks::RunnerHooks;
use tddy_core::workflow::recipe::{WorkflowEventSender, WorkflowRecipe};
use tddy_core::workflow::task::{EndTask, TaskResult};
use tddy_workflow::hints::GoalHints;
use tddy_workflow::ids::{GoalId, WorkflowState};
use tddy_workflow_recipes_api::api::recipe_resolver::WorkflowRecipes;

const THE_GOAL: &str = "work";

/// Recipes that answer every name with a [`OneGoalRecipe`] of that name.
pub struct OneGoalRecipes;

impl WorkflowRecipes for OneGoalRecipes {
    fn recipe_of(
        &self,
        _git: &tddy_git_exec_contract::GitProgram,
        _plumbing: Arc<dyn tddy_git_api::api::GitPlumbing>,
        recipe_name: &str,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Result<Arc<dyn WorkflowRecipe>, String> {
        Ok(Arc::new(OneGoalRecipe {
            name: recipe_name.to_string(),
        }))
    }
}

/// A recipe named after what it was asked for, with a graph of one goal.
struct OneGoalRecipe {
    name: String,
}

struct NoHooks;

impl RunnerHooks for NoHooks {
    fn before_task(
        &self,
        _task_id: &str,
        _context: &Context,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    fn after_task(
        &self,
        _task_id: &str,
        _context: &Context,
        _result: &TaskResult,
    ) -> Result<(), Box<dyn std::error::Error + Send + Sync>> {
        Ok(())
    }

    fn on_error(
        &self,
        _task_id: &str,
        _context: &Context,
        _error: &(dyn std::error::Error + Send + Sync),
    ) {
    }
}

impl WorkflowRecipe for OneGoalRecipe {
    fn name(&self) -> &str {
        &self.name
    }

    fn build_graph(
        &self,
        _backend: Arc<dyn CodingBackend>,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        _tasks: Arc<dyn tddy_workflow_engine_api::api::GoalTasks>,
    ) -> Graph {
        GraphBuilder::new(self.name.clone())
            .add_task(Arc::new(EndTask::new(THE_GOAL)))
            .build()
    }

    fn create_hooks(&self, _event_tx: Option<WorkflowEventSender>) -> Arc<dyn RunnerHooks> {
        Arc::new(NoHooks)
    }

    fn goal_hints(&self, _goal_id: &GoalId) -> Option<GoalHints> {
        None
    }

    fn goal_ids(&self) -> Vec<GoalId> {
        vec![GoalId::new(THE_GOAL)]
    }

    fn submit_key(&self, goal_id: &GoalId) -> GoalId {
        goal_id.clone()
    }

    fn next_goal_for_state(&self, _state: &WorkflowState) -> Option<GoalId> {
        None
    }

    fn status_for_state(&self, _state: &WorkflowState) -> &'static str {
        "Active"
    }

    fn initial_state(&self) -> WorkflowState {
        WorkflowState::new("Init")
    }

    fn start_goal(&self) -> GoalId {
        GoalId::new(THE_GOAL)
    }

    fn default_models(&self) -> BTreeMap<GoalId, String> {
        BTreeMap::new()
    }

    fn goal_requires_session_dir(&self, _goal_id: &GoalId) -> bool {
        false
    }

    fn plain_goal_cli_output(
        &self,
        _goal_id: &GoalId,
        _output: Option<&str>,
        _session_dir: &Path,
    ) -> Result<(), String> {
        Ok(())
    }
}
