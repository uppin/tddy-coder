//! The engine behind the interface's ports.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;

use crate::api::{
    AgentOrchestration, AgentOrchestrationStart, WorkflowEngines, WorkflowRecipe, WorkflowRunError,
    WorkflowRuns,
};
use crate::changeset::Changeset;
use crate::workflow::controller::WorkflowController;
use crate::workflow::engine::WorkflowEngine;
use crate::workflow::goal_tasks::EngineGoalTasks;
use crate::workflow::graph::ExecutionResult;
use crate::workflow::hooks::RunnerHooks;
use crate::workflow::ids::GoalId;
use crate::workflow::orchestration::{orchestration_hints, orchestration_system_prompt};
use crate::workflow::session::Session;
use crate::SharedBackend;

/// The engines of this crate: [`WorkflowEngine`] and [`WorkflowController`] over a recipe.
#[derive(Debug, Default, Clone, Copy)]
pub struct RecipeEngines;

impl WorkflowEngines for RecipeEngines {
    fn engine(
        &self,
        recipe: Arc<dyn WorkflowRecipe>,
        backend: SharedBackend,
        storage_dir: PathBuf,
        hooks: Option<Arc<dyn RunnerHooks>>,
        fs: Arc<dyn tddy_fs_contract::Fs>,
    ) -> Arc<dyn WorkflowRuns> {
        Arc::new(WorkflowEngine::with_fs(
            recipe,
            backend,
            storage_dir,
            hooks,
            fs,
        ))
    }

    fn start_goal_for_session_continue(
        &self,
        recipe: &dyn WorkflowRecipe,
        changeset: &Changeset,
    ) -> GoalId {
        super::start_goal_for_session_continue(recipe, changeset)
    }

    fn agent_orchestration(&self, start: AgentOrchestrationStart) -> AgentOrchestration {
        let AgentOrchestrationStart {
            fs,
            recipe,
            backend,
            session_dir,
            event_tx,
            start,
        } = start;
        let system_prompt = orchestration_system_prompt(recipe.as_ref(), &start);
        let hints = orchestration_hints(recipe.as_ref(), &start);
        let graph = Arc::new(recipe.build_graph(backend, fs.clone(), Arc::new(EngineGoalTasks)));
        let controller =
            WorkflowController::new_at(fs, recipe, graph, session_dir, event_tx, start);
        AgentOrchestration {
            transitions: Arc::new(controller),
            system_prompt,
            hints,
            agent_output_sink: super::get_agent_sink(),
            progress_sink: super::get_progress_sink(),
        }
    }
}

#[async_trait]
impl WorkflowRuns for WorkflowEngine {
    async fn run_goal(
        &self,
        goal: &GoalId,
        context_values: HashMap<String, Value>,
    ) -> Result<ExecutionResult, WorkflowRunError> {
        WorkflowEngine::run_goal(self, goal, context_values).await
    }

    async fn run_full_workflow(
        &self,
        context_values: HashMap<String, Value>,
    ) -> Result<ExecutionResult, WorkflowRunError> {
        WorkflowEngine::run_full_workflow(self, context_values).await
    }

    async fn run_workflow_from(
        &self,
        goal: &GoalId,
        context_values: HashMap<String, Value>,
    ) -> Result<ExecutionResult, WorkflowRunError> {
        WorkflowEngine::run_workflow_from(self, goal, context_values).await
    }

    async fn run_session(&self, session_id: &str) -> Result<ExecutionResult, WorkflowRunError> {
        WorkflowEngine::run_session(self, session_id).await
    }

    async fn update_session_context(
        &self,
        session_id: &str,
        updates: HashMap<String, Value>,
    ) -> Result<(), WorkflowRunError> {
        WorkflowEngine::update_session_context(self, session_id, updates).await
    }

    async fn get_session(&self, session_id: &str) -> Result<Option<Session>, WorkflowRunError> {
        WorkflowEngine::get_session(self, session_id).await
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::api::GoalTasks;
    use crate::backend::{CodingBackend, InvokeRequest, InvokeResponse};
    use crate::error::BackendError;
    use crate::toolcall::TransitionRelayOutcome;
    use crate::workflow::graph::{Graph, GraphBuilder};
    use crate::workflow::ids::WorkflowState;
    use crate::workflow::task::EndTask;
    use std::collections::BTreeMap;
    use std::path::Path;
    use tddy_workflow::sinks::{AgentOutputSink, ProgressSink};

    /// The backend an orchestration is started with and never invokes.
    struct UnusedBackend;

    #[async_trait]
    impl CodingBackend for UnusedBackend {
        async fn invoke(&self, _request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
            unimplemented!("orchestration tests never invoke the backend")
        }

        fn name(&self) -> &str {
            "unused"
        }
    }

    /// `a -> b`, with nothing to run.
    struct TwoGoalRecipe;

    impl WorkflowRecipe for TwoGoalRecipe {
        fn name(&self) -> &str {
            "two_goal"
        }

        fn build_graph(
            &self,
            _backend: Arc<dyn CodingBackend>,
            _fs: Arc<dyn tddy_fs_contract::Fs>,
            _tasks: Arc<dyn GoalTasks>,
        ) -> Graph {
            two_goal_graph()
        }

        fn create_hooks(
            &self,
            _event_tx: Option<crate::api::WorkflowEventSender>,
        ) -> Arc<dyn RunnerHooks> {
            unimplemented!("TwoGoalRecipe is not driven by the engine")
        }

        fn goal_hints(&self, _goal_id: &GoalId) -> Option<tddy_workflow::GoalHints> {
            None
        }

        fn goal_ids(&self) -> Vec<GoalId> {
            vec![GoalId::new("a"), GoalId::new("b")]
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
            WorkflowState::new("a")
        }

        fn start_goal(&self) -> GoalId {
            GoalId::new("a")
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

    fn two_goal_graph() -> Graph {
        GraphBuilder::new("two_goal")
            .add_task(Arc::new(EndTask::new("a")))
            .add_task(Arc::new(EndTask::new("b")))
            .add_edge("a", "b")
            .build()
    }

    fn a_start() -> AgentOrchestrationStart {
        AgentOrchestrationStart {
            fs: tddy_fs_testing::disk_fs(),
            recipe: Arc::new(TwoGoalRecipe),
            backend: Arc::new(UnusedBackend),
            session_dir: None,
            event_tx: None,
            start: GoalId::new("a"),
        }
    }

    #[test]
    fn an_orchestration_carries_the_prompt_and_hints_composed_from_the_recipe() {
        // Given
        let current = GoalId::new("a");

        // When
        let orchestration = RecipeEngines.agent_orchestration(a_start());

        // Then
        assert_eq!(
            orchestration.system_prompt,
            orchestration_system_prompt(&TwoGoalRecipe, &current)
        );
        assert_eq!(
            orchestration.hints.allowed_tools,
            orchestration_hints(&TwoGoalRecipe, &current).allowed_tools
        );
    }

    #[test]
    fn an_orchestration_commits_transitions_through_the_controller() {
        // Given
        let orchestration = RecipeEngines.agent_orchestration(a_start());

        // When
        let outcome = orchestration.transitions.handle_transition("b", false);

        // Then
        assert!(
            matches!(outcome, TransitionRelayOutcome::Committed { .. }),
            "a -> b is an edge of the graph, so the controller accepts it"
        );
    }

    #[test]
    fn an_orchestration_hands_on_the_sinks_set_on_the_calling_thread() {
        // Given
        crate::workflow::set_sinks(
            Some(AgentOutputSink::new(|_: &str| {})),
            Some(ProgressSink::new(|_| {})),
        );

        // When
        let orchestration = RecipeEngines.agent_orchestration(a_start());
        crate::workflow::clear_sinks();

        // Then
        assert!(orchestration.agent_output_sink.is_some());
        assert!(orchestration.progress_sink.is_some());
    }
}
