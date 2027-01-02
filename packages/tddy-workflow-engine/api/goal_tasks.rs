//! What the engine gives a recipe to build its graph from.

use std::sync::Arc;

use tddy_agent_backend_api::api::backend::CodingBackend;
use tddy_fs_contract::Fs;
use tddy_graph::task::Task;
use tddy_workflow::ids::GoalId;
use tddy_workflow::sinks::TaskSinks;

use super::recipe::WorkflowRecipe;

/// What the engine gives a recipe to build its graph from.
pub trait GoalTasks: Send + Sync {
    /// The task that invokes `backend` for `goal_id`, with the hints, submit key and submit policy
    /// `recipe` states for it.
    fn backend_invoke(
        &self,
        id: &str,
        goal_id: GoalId,
        recipe: Arc<dyn WorkflowRecipe>,
        backend: Arc<dyn CodingBackend>,
        fs: Arc<dyn Fs>,
    ) -> Arc<dyn Task>;

    /// The sinks of the task that is running on the calling thread.
    fn task_sinks(&self) -> TaskSinks;
}
