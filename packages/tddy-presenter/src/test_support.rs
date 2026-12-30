//! Test ports of the presenter's unit tests: a host that runs no workflow and touches no
//! process-global state, and a backend that answers an empty turn.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_fs_contract::Fs;
use tddy_graph::graph::ExecutionResult;
use tddy_graph::hooks::RunnerHooks;
use tddy_graph::session::Session;
use tddy_log_api::api::SessionLogs;
use tddy_session_store_api::api::error::BackendError;
use tddy_workflow::ids::GoalId;
use tddy_workflow_engine_api::api::{
    AgentOrchestration, AgentOrchestrationStart, WorkflowEngines, WorkflowRunError, WorkflowRuns,
};

use crate::backend::{CodingBackend, InvokeRequest, InvokeResponse, SharedBackend};
use crate::changeset::Changeset;
use crate::presenter::WorkflowHost;
use crate::WorkflowRecipe;

/// A host over the disk filesystem whose engines' runs all end in an error.
pub fn a_workflow_host() -> WorkflowHost {
    WorkflowHost {
        fs: tddy_fs_testing::disk_fs(),
        engines: Arc::new(NoEngines),
        logs: Arc::new(NoLogs),
    }
}

/// Engines that run nothing.
struct NoEngines;

impl WorkflowEngines for NoEngines {
    fn engine(
        &self,
        _recipe: Arc<dyn WorkflowRecipe>,
        _backend: SharedBackend,
        _storage_dir: PathBuf,
        _hooks: Option<Arc<dyn RunnerHooks>>,
        _fs: Arc<dyn Fs>,
    ) -> Arc<dyn WorkflowRuns> {
        Arc::new(NoRuns)
    }

    fn start_goal_for_session_continue(
        &self,
        recipe: &dyn WorkflowRecipe,
        _changeset: &Changeset,
    ) -> GoalId {
        recipe.start_goal()
    }

    fn agent_orchestration(&self, _start: AgentOrchestrationStart) -> AgentOrchestration {
        unimplemented!("no presenter unit test runs an agent-driven session")
    }
}

/// The runs of an engine that runs nothing.
struct NoRuns;

fn no_engine() -> WorkflowRunError {
    "the presenter's unit tests run no workflow engine".into()
}

#[async_trait::async_trait]
impl WorkflowRuns for NoRuns {
    async fn run_goal(
        &self,
        _goal: &GoalId,
        _context_values: HashMap<String, serde_json::Value>,
    ) -> Result<ExecutionResult, WorkflowRunError> {
        Err(no_engine())
    }

    async fn run_full_workflow(
        &self,
        _context_values: HashMap<String, serde_json::Value>,
    ) -> Result<ExecutionResult, WorkflowRunError> {
        Err(no_engine())
    }

    async fn run_workflow_from(
        &self,
        _goal: &GoalId,
        _context_values: HashMap<String, serde_json::Value>,
    ) -> Result<ExecutionResult, WorkflowRunError> {
        Err(no_engine())
    }

    async fn run_session(&self, _session_id: &str) -> Result<ExecutionResult, WorkflowRunError> {
        Err(no_engine())
    }

    async fn update_session_context(
        &self,
        _session_id: &str,
        _updates: HashMap<String, serde_json::Value>,
    ) -> Result<(), WorkflowRunError> {
        Err(no_engine())
    }

    async fn get_session(&self, _session_id: &str) -> Result<Option<Session>, WorkflowRunError> {
        Err(no_engine())
    }
}

/// A log sink that leaves the process's logger alone.
struct NoLogs;

impl SessionLogs for NoLogs {
    fn redirect_debug_output(&self, _fs: Arc<dyn Fs>, _path: &Path) {}

    fn resolve_log_defaults(
        &self,
        _fs: Arc<dyn Fs>,
        conversation_output_path: Option<PathBuf>,
        _debug_output_path: Option<&Path>,
        _session_dir: &Path,
    ) -> Option<PathBuf> {
        conversation_output_path
    }
}

/// A backend whose every turn answers nothing.
pub struct EmptyTurnBackend;

#[async_trait::async_trait]
impl CodingBackend for EmptyTurnBackend {
    async fn invoke(&self, _request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
        Ok(InvokeResponse {
            output: String::new(),
            exit_code: 0,
            session_id: None,
            questions: vec![],
            raw_stream: None,
            stderr: None,
        })
    }

    fn name(&self) -> &str {
        "stub"
    }
}
