//! `AgentSessionRunner` — the Claude-first, **agent-driven** workflow runner.
//!
//! Where [`crate::presenter::workflow_runner::run_workflow`] drives the engine (respawning the agent
//! per goal), this runs the **whole workflow in one backend invocation**. The agent is the
//! orchestrator: it works, then calls `tddy-tools transition --to <goal>` to advance the engine's
//! controller, reads the returned instructions, and continues in the same chat. No per-goal
//! respawn.
//!
//! Pause gates (clarification via `tddy-tools ask`, approvals) are unchanged — they still relay
//! through the presenter's tool-call loop *concurrently* with this blocking invoke, so nothing
//! extra is needed here for them.

use std::path::PathBuf;
use std::sync::mpsc;
use std::sync::Arc;

use tddy_workflow::ids::GoalId;
use tddy_workflow_engine_api::api::{AgentOrchestration, AgentOrchestrationStart};

use crate::backend::{CodingBackend, InvokeRequest, SessionMode, SharedBackend};
use crate::presenter::{WorkflowCompletePayload, WorkflowEvent, WorkflowHost};
use crate::WorkflowRecipe;

/// Backends capable of the agent-driven runner (single persistent session + subagents). Additive:
/// everything else keeps the engine path. Gated further by an explicit opt-in in the selector, so
/// enabling agent-driven mode is never implicit.
pub fn backend_is_agent_driven(backend_name: &str) -> bool {
    matches!(backend_name, "claude" | "claude-acp")
}

/// Whether agent-driven orchestration is opted into for this process (env `TDDY_AGENT_DRIVEN`).
/// Kept explicit so the default remains the engine path and existing flows/tests are unaffected.
pub fn agent_driven_enabled() -> bool {
    std::env::var("TDDY_AGENT_DRIVEN")
        .map(|v| matches!(v.trim(), "1" | "true" | "yes" | "on"))
        .unwrap_or(false)
}

/// Inputs for one agent-driven session run.
pub struct AgentSessionConfig {
    /// The filesystem the session's graph and state are persisted through, and the engines that
    /// control it.
    pub host: WorkflowHost,
    pub recipe: Arc<dyn WorkflowRecipe>,
    pub backend: SharedBackend,
    pub event_tx: mpsc::Sender<WorkflowEvent>,
    pub session_dir: Option<PathBuf>,
    pub session_id: Option<String>,
    pub model: Option<String>,
    /// The user's feature/request that seeds the session.
    pub initial_prompt: String,
    pub working_dir: Option<PathBuf>,
    pub socket_path: Option<PathBuf>,
    pub conversation_output_path: Option<PathBuf>,
    pub debug: bool,
    /// Resume target; defaults to `recipe.start_goal()`.
    pub start_goal: Option<GoalId>,
}

/// Run one agent-driven session to completion. Emits `GoalStarted`, then `StateChange`/`GoalStarted`
/// for each committed transition (via the controller), then `WorkflowComplete`.
pub async fn run_agent_session(config: AgentSessionConfig) {
    let AgentSessionConfig {
        host,
        recipe,
        backend,
        event_tx,
        session_dir,
        session_id,
        model,
        initial_prompt,
        working_dir,
        socket_path,
        conversation_output_path,
        debug,
        start_goal,
    } = config;

    let graph = Arc::new(recipe.build_graph(backend.as_arc(), Arc::clone(&host.fs)));
    let start = start_goal.unwrap_or_else(|| recipe.start_goal());

    let AgentOrchestration {
        transitions,
        system_prompt,
        hints,
        agent_output_sink,
        progress_sink,
    } = host.engines.agent_orchestration(AgentOrchestrationStart {
        fs: host.fs,
        recipe: recipe.clone(),
        graph,
        session_dir: session_dir.clone(),
        event_tx: Some(event_tx.clone()),
        start: start.clone(),
    });

    // Register so `tddy-tools transition` (relayed through the toolcall listener) reaches this
    // controller. Cleared on completion below.
    crate::toolcall::register_transition_handler(transitions);

    // Announce the starting goal for the UI (mirrors the engine path's GoalStarted).
    let _ = event_tx.send(WorkflowEvent::GoalStarted(start.to_string()));

    let request = InvokeRequest {
        prompt: initial_prompt,
        system_prompt: Some(system_prompt),
        system_prompt_path: None,
        goal_id: start.clone(),
        submit_key: start.clone(),
        hints,
        model,
        session: session_id.map(SessionMode::Fresh),
        working_dir,
        debug,
        agent_output: true,
        agent_output_sink,
        progress_sink,
        conversation_output_path,
        inherit_stdin: false,
        extra_allowed_tools: None,
        socket_path,
        session_dir: session_dir.clone(),
        remote: None,
    };

    let result = backend.invoke(request).await;

    crate::toolcall::clear_transition_handler();

    let payload = match result {
        Ok(resp) => Ok(WorkflowCompletePayload {
            summary: recipe
                .summarize_last_goal_output(&resp.output)
                .unwrap_or_else(|| "Workflow session complete".to_string()),
            session_dir,
        }),
        Err(e) => Err(format!("agent session failed: {e}")),
    };
    let _ = event_tx.send(WorkflowEvent::WorkflowComplete(payload));
}
