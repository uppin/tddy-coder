//! Doubles for the ports a recipe is built from, for unit tests that only look at what the recipe
//! states: nothing here is ever run.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_agent_backend_api::api::backend::{CodingBackend, InvokeRequest, InvokeResponse};
use tddy_session_store_api::api::error::BackendError;
use tddy_session_worktree_api::api::session_worktrees::SessionWorktreeSetup;
use tddy_graph::task::{EndTask, Task};
use tddy_workflow::ids::GoalId;
use tddy_workflow::sinks::TaskSinks;
use tddy_workflow_engine_api::api::{GoalTasks, WorkflowRecipe};

struct UninvokedBackend;

#[async_trait]
impl CodingBackend for UninvokedBackend {
    async fn invoke(&self, _request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
        unreachable!("a test that builds a graph invokes no backend")
    }

    fn name(&self) -> &str {
        "uninvoked"
    }
}

/// Gives every goal a task that ends the workflow, so a graph's shape can be read.
struct EndingGoalTasks;

impl GoalTasks for EndingGoalTasks {
    fn backend_invoke(
        &self,
        id: &str,
        _goal_id: GoalId,
        _recipe: Arc<dyn WorkflowRecipe>,
        _backend: Arc<dyn CodingBackend>,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Arc<dyn Task> {
        Arc::new(EndTask::new(id))
    }

    fn task_sinks(&self) -> TaskSinks {
        TaskSinks::default()
    }
}

#[derive(Debug)]
struct UnusedWorktreeSetup;

impl SessionWorktreeSetup for UnusedWorktreeSetup {
    fn set_up_with_optional_chain_base(
        &self,
        _repo_root: &std::path::Path,
        _session_dir: &std::path::Path,
        _optional_chain_base_ref: Option<&str>,
    ) -> Result<std::path::PathBuf, String> {
        unreachable!("this test sets up no worktree")
    }
}

pub(crate) fn uninvoked_backend() -> Arc<dyn CodingBackend> {
    Arc::new(UninvokedBackend)
}

pub(crate) fn ending_goal_tasks() -> Arc<dyn GoalTasks> {
    Arc::new(EndingGoalTasks)
}

pub(crate) fn unused_worktree_setup() -> Arc<dyn SessionWorktreeSetup> {
    Arc::new(UnusedWorktreeSetup)
}
