//! The engine's [`GoalTasks`]: [`BackendInvokeTask`] and the sinks of the calling thread.

use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_graph::task::Task;
use tddy_workflow::sinks::TaskSinks;

use crate::api::{GoalTasks, WorkflowRecipe};
use crate::backend::CodingBackend;
use crate::workflow::backend_invoke_task::BackendInvokeTask;
use crate::workflow::ids::GoalId;

/// The tasks a recipe's graph is built from.
#[derive(Debug, Default, Clone, Copy)]
pub struct EngineGoalTasks;

impl GoalTasks for EngineGoalTasks {
    fn backend_invoke(
        &self,
        id: &str,
        goal_id: GoalId,
        recipe: Arc<dyn WorkflowRecipe>,
        backend: Arc<dyn CodingBackend>,
        fs: Arc<dyn Fs>,
    ) -> Arc<dyn Task> {
        Arc::new(BackendInvokeTask::from_recipe(
            id, goal_id, recipe, backend, fs,
        ))
    }

    fn task_sinks(&self) -> TaskSinks {
        TaskSinks {
            agent_output: super::get_agent_sink(),
            progress: super::get_progress_sink(),
        }
    }
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeMap;
    use std::path::Path;
    use std::sync::Mutex;

    use tddy_graph::context::Context;
    use tddy_graph::graph::Graph;
    use tddy_graph::hooks::RunnerHooks;
    use tddy_workflow::ids::WorkflowState;
    use tddy_workflow::{GoalHints, PermissionHint};

    use super::*;
    use crate::api::WorkflowEventSender;
    use crate::backend::{InvokeRequest, InvokeResponse};
    use crate::error::BackendError;

    /// Keeps what it was asked and answers with plain output.
    #[derive(Default)]
    struct RecordingBackend {
        asked: Mutex<Vec<(String, Vec<String>)>>,
    }

    #[async_trait::async_trait]
    impl CodingBackend for RecordingBackend {
        async fn invoke(&self, request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
            self.asked.lock().unwrap().push((
                request.submit_key.to_string(),
                request.hints.allowed_tools.clone(),
            ));
            Ok(InvokeResponse {
                output: "done".to_string(),
                exit_code: 0,
                session_id: None,
                questions: Vec::new(),
                raw_stream: None,
                stderr: None,
            })
        }

        fn name(&self) -> &str {
            "recording"
        }
    }

    struct HintedRecipe;

    impl WorkflowRecipe for HintedRecipe {
        fn name(&self) -> &str {
            "hinted"
        }

        fn build_graph(
            &self,
            _backend: Arc<dyn CodingBackend>,
            _fs: Arc<dyn Fs>,
            _tasks: Arc<dyn GoalTasks>,
        ) -> Graph {
            unimplemented!("the task is built directly")
        }

        fn create_hooks(&self, _event_tx: Option<WorkflowEventSender>) -> Arc<dyn RunnerHooks> {
            unimplemented!("the task is run without hooks")
        }

        fn goal_hints(&self, goal_id: &GoalId) -> Option<GoalHints> {
            Some(GoalHints {
                display_name: goal_id.to_string(),
                permission: PermissionHint::ReadOnly,
                allowed_tools: vec!["Read(hinted)".to_string()],
                default_model: None,
                agent_output: false,
                agent_cli_plan_mode: false,
                claude_nonzero_exit_ok_if_structured_response: false,
            })
        }

        fn goal_ids(&self) -> Vec<GoalId> {
            vec![GoalId::new("a")]
        }

        fn submit_key(&self, _goal_id: &GoalId) -> GoalId {
            GoalId::new("a-submitted")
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

        fn goal_requires_tddy_tools_submit(&self, _goal_id: &GoalId) -> bool {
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

    #[tokio::test]
    async fn a_goal_task_carries_the_recipes_hints_and_submit_key_to_the_backend() {
        // Given
        let backend = Arc::new(RecordingBackend::default());
        let task = EngineGoalTasks.backend_invoke(
            "a",
            GoalId::new("a"),
            Arc::new(HintedRecipe),
            backend.clone(),
            tddy_fs_testing::disk_fs(),
        );

        // When
        task.run(Context::new()).await.expect("the task must run");

        // Then
        assert_eq!(
            *backend.asked.lock().unwrap(),
            vec![("a-submitted".to_string(), vec!["Read(hinted)".to_string()])]
        );
    }
}
