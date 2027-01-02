//! The agent-driven session runner over the real workflow controller: what one invocation's
//! `transition` calls commit.

use std::collections::BTreeMap;
use std::path::Path;
use std::sync::{mpsc, Arc};

use tddy_agent_backend_api::api::backend::{
    CodingBackend, InvokeRequest, InvokeResponse, SharedBackend,
};
use tddy_graph::graph::{Graph, GraphBuilder};
use tddy_graph::hooks::RunnerHooks;
use tddy_graph::task::EndTask;
use tddy_log::ProcessLog;
use tddy_presenter::presenter::{run_agent_session, AgentSessionConfig};
use tddy_presenter::{WorkflowEvent, WorkflowHost};
use tddy_session_store_api::api::error::BackendError;
use tddy_toolcall_api::api::transition_handler;
use tddy_workflow::hints::{GoalHints, PermissionHint};
use tddy_workflow::ids::{GoalId, WorkflowState};
use tddy_workflow_engine::RecipeEngines;
use tddy_workflow_engine_api::api::{WorkflowEventSender, WorkflowRecipe};

/// Serializes tests that register the *process-global* transition handler, which they otherwise
/// race over under the default parallel test runner.
static HANDLER_LOCK: std::sync::Mutex<()> = std::sync::Mutex::new(());

/// A minimal linear recipe: `a -> b -> c -> end`. `goal_instructions` returns distinctive text.
#[derive(Debug, Clone, Copy, Default)]
struct LinearTestRecipe;

impl WorkflowRecipe for LinearTestRecipe {
    fn name(&self) -> &str {
        "linear_test"
    }

    fn build_graph(
        &self,
        _backend: Arc<dyn CodingBackend>,
        _fs: Arc<dyn tddy_fs_contract::Fs>,
        _tasks: Arc<dyn tddy_workflow_engine_api::api::GoalTasks>,
    ) -> Graph {
        GraphBuilder::new("linear_test")
            .add_task(Arc::new(EndTask::new("a")))
            .add_task(Arc::new(EndTask::new("b")))
            .add_task(Arc::new(EndTask::new("c")))
            .add_task(Arc::new(EndTask::new("end")))
            .add_edge("a", "b")
            .add_edge("b", "c")
            .add_edge("c", "end")
            .build()
    }

    fn create_hooks(&self, _tx: Option<WorkflowEventSender>) -> Arc<dyn RunnerHooks> {
        unimplemented!("LinearTestRecipe is not driven by the engine")
    }

    fn goal_hints(&self, goal_id: &GoalId) -> Option<GoalHints> {
        Some(GoalHints {
            display_name: goal_id.to_string(),
            permission: PermissionHint::AcceptEdits,
            allowed_tools: vec![format!("Tool_{goal_id}")],
            default_model: None,
            agent_output: true,
            agent_cli_plan_mode: false,
            claude_nonzero_exit_ok_if_structured_response: false,
        })
    }

    fn goal_ids(&self) -> Vec<GoalId> {
        ["a", "b", "c"].into_iter().map(GoalId::new).collect()
    }

    fn goal_instructions(&self, goal_id: &GoalId) -> String {
        format!("INSTRUCTIONS:{goal_id}")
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

/// A backend whose every turn performs the scripted `(to, provisional)` transitions through the
/// process-global transition handler, as a real agent would via `tddy-tools transition`.
struct ScriptedBackend {
    transitions: Vec<(String, bool)>,
}

#[async_trait::async_trait]
impl CodingBackend for ScriptedBackend {
    async fn invoke(&self, _request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
        if let Some(handler) = transition_handler() {
            for (to, provisional) in &self.transitions {
                let _ = handler.handle_transition(to, *provisional);
            }
        }
        Ok(InvokeResponse {
            output: "done".to_string(),
            exit_code: 0,
            session_id: None,
            questions: vec![],
            raw_stream: None,
            stderr: None,
        })
    }

    fn name(&self) -> &str {
        "mock"
    }
}

/// Run one agent session over the linear recipe with an agent scripted to make `transitions`.
async fn run_scripted_session(
    session_id: &str,
    transitions: Vec<(String, bool)>,
) -> Vec<WorkflowEvent> {
    let (event_tx, event_rx) = mpsc::channel();
    run_agent_session(AgentSessionConfig {
        host: WorkflowHost {
            fs: tddy_fs_testing::disk_fs(),
            engines: Arc::new(RecipeEngines),
            logs: Arc::new(ProcessLog),
        },
        recipe: Arc::new(LinearTestRecipe),
        backend: SharedBackend::from_arc(Arc::new(ScriptedBackend { transitions })),
        event_tx,
        session_dir: None,
        session_id: Some(session_id.to_string()),
        model: None,
        initial_prompt: "build a thing".to_string(),
        working_dir: None,
        socket_path: None,
        conversation_output_path: None,
        debug: false,
        start_goal: None,
    })
    .await;
    event_rx.try_iter().collect()
}

fn state_changes(events: &[WorkflowEvent]) -> Vec<(String, String)> {
    events
        .iter()
        .filter_map(|e| match e {
            WorkflowEvent::StateChange { from, to } => Some((from.clone(), to.clone())),
            _ => None,
        })
        .collect()
}

/// A single agent-driven invoke drives the whole workflow: the (mocked) agent performs
/// authoritative transitions a→b→c, the controller commits each (StateChange + GoalStarted),
/// and the run ends with WorkflowComplete. No per-goal respawn (one invoke).
// Held across `.await` to serialize the process-global handler registry; safe under the
// single-threaded `#[tokio::test]` runtime (the guard never moves across threads).
#[allow(clippy::await_holding_lock)]
#[tokio::test]
async fn agent_session_drives_workflow_via_transitions_in_one_invoke() {
    let _guard = HANDLER_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    // Given a linear recipe (a->b->c) and an agent scripted to commit a->b then b->c
    let transitions = vec![("b".to_string(), false), ("c".to_string(), false)];

    // When running the whole workflow as one agent session
    let events = run_scripted_session("sess-1", transitions).await;

    // Then goals start a->b->c, states change a->b->c, and the run completes
    let goal_starts: Vec<String> = events
        .iter()
        .filter_map(|e| match e {
            WorkflowEvent::GoalStarted(g) => Some(g.clone()),
            _ => None,
        })
        .collect();
    assert_eq!(goal_starts, vec!["a", "b", "c"]);

    assert_eq!(
        state_changes(&events),
        vec![
            ("a".to_string(), "b".to_string()),
            ("b".to_string(), "c".to_string())
        ]
    );

    assert!(matches!(
        events.last(),
        Some(WorkflowEvent::WorkflowComplete(Ok(_)))
    ));
}

/// A subagent's provisional transition (a→b --provisional) does NOT advance the workflow; the
/// orchestrator's subsequent authoritative a→b commit does. Verifies the code-enforced go/no-go.
#[allow(clippy::await_holding_lock)] // see note on the sibling test
#[tokio::test]
async fn subagent_provisional_transition_needs_orchestrator_commit() {
    let _guard = HANDLER_LOCK.lock().unwrap_or_else(|e| e.into_inner());

    // Given an agent scripted to make a provisional a->b (subagent) then an authoritative a->b
    let transitions = vec![
        ("b".to_string(), true),  // subagent: provisional, must not commit
        ("b".to_string(), false), // orchestrator: verified, commit
    ];

    // When running the agent session
    let events = run_scripted_session("sess-2", transitions).await;

    // Then only ONE committed a->b StateChange results (the provisional one did not advance)
    assert_eq!(
        state_changes(&events),
        vec![("a".to_string(), "b".to_string())]
    );
}
