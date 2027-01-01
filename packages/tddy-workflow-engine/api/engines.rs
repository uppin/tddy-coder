//! The ports of the workflow engine: building engines, asking it about a recipe, and running one.

use std::collections::HashMap;
use std::path::PathBuf;
use std::sync::Arc;

use async_trait::async_trait;
use serde_json::Value;
use tddy_agent_backend_api::api::backend::{CodingBackend, SharedBackend};
use tddy_changeset_api::api::changeset::Changeset;
use tddy_fs_contract::Fs;
use tddy_graph::graph::ExecutionResult;
use tddy_graph::hooks::RunnerHooks;
use tddy_graph::session::Session;
use tddy_toolcall_api::api::TransitionHandler;
use tddy_workflow::hints::GoalHints;
use tddy_workflow::ids::GoalId;
use tddy_workflow::sinks::{AgentOutputSink, ProgressSink};

use super::recipe::{WorkflowEventSender, WorkflowRecipe};

/// Why a run, or a read or write of its session, failed.
pub type WorkflowRunError = Box<dyn std::error::Error + Send + Sync>;

/// Builds workflow engines and answers the engine's questions about a recipe.
pub trait WorkflowEngines: Send + Sync {
    /// An engine for `recipe`: its graph run against `backend`, its sessions kept in `storage_dir`.
    /// When `hooks` is `None`, the recipe's own hooks are used.
    fn engine(
        &self,
        recipe: Arc<dyn WorkflowRecipe>,
        backend: SharedBackend,
        storage_dir: PathBuf,
        hooks: Option<Arc<dyn RunnerHooks>>,
        fs: Arc<dyn Fs>,
    ) -> Arc<dyn WorkflowRuns>;

    /// The goal a continuing session resumes at.
    fn start_goal_for_session_continue(
        &self,
        recipe: &dyn WorkflowRecipe,
        changeset: &Changeset,
    ) -> GoalId;

    /// The controller of an agent-driven session, with what the agent's one invocation is given.
    fn agent_orchestration(&self, start: AgentOrchestrationStart) -> AgentOrchestration;
}

/// What an agent-driven session is controlled from.
pub struct AgentOrchestrationStart {
    pub fs: Arc<dyn Fs>,
    pub recipe: Arc<dyn WorkflowRecipe>,
    /// The backend the engine builds the controlled graph against.
    pub backend: Arc<dyn CodingBackend>,
    pub session_dir: Option<PathBuf>,
    pub event_tx: Option<WorkflowEventSender>,
    pub start: GoalId,
}

/// The controller of an agent-driven session and what its one invocation is given.
pub struct AgentOrchestration {
    /// Commits the transitions the agent asks for.
    pub transitions: Arc<dyn TransitionHandler>,
    pub system_prompt: String,
    pub hints: GoalHints,
    /// The engine's agent-output sink of the calling thread.
    pub agent_output_sink: Option<AgentOutputSink>,
    /// The engine's progress sink of the calling thread.
    pub progress_sink: Option<ProgressSink>,
}

/// The runs of one engine.
#[async_trait]
pub trait WorkflowRuns: Send + Sync {
    /// Run a single goal.
    async fn run_goal(
        &self,
        goal: &GoalId,
        context_values: HashMap<String, Value>,
    ) -> Result<ExecutionResult, WorkflowRunError>;

    /// Run the workflow from its start goal until it completes, fails or waits for input.
    async fn run_full_workflow(
        &self,
        context_values: HashMap<String, Value>,
    ) -> Result<ExecutionResult, WorkflowRunError>;

    /// Run the workflow from `goal` until it completes, fails or waits for input.
    async fn run_workflow_from(
        &self,
        goal: &GoalId,
        context_values: HashMap<String, Value>,
    ) -> Result<ExecutionResult, WorkflowRunError>;

    /// Run one step of an existing session.
    async fn run_session(&self, session_id: &str) -> Result<ExecutionResult, WorkflowRunError>;

    /// Add `updates` to a session's context and save it.
    async fn update_session_context(
        &self,
        session_id: &str,
        updates: HashMap<String, Value>,
    ) -> Result<(), WorkflowRunError>;

    /// The session with `session_id`, if one is stored.
    async fn get_session(&self, session_id: &str) -> Result<Option<Session>, WorkflowRunError>;
}
