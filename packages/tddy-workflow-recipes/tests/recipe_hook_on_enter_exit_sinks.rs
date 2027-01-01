//! Acceptance test: recipe `RunnerHooks` impls hand the runner their sinks from `on_enter_task`.
//!
//! Feature: docs/ft/coder/discovery-agent.md (Phase A criterion 6)
//!
//! The runner installs what `on_enter_task` returns for the run of the task and clears it after;
//! these tests pin what the recipes return.

use std::sync::mpsc;
use std::time::Duration;

use tddy_graph::context::Context;
use tddy_graph::hooks::RunnerHooks;
use tddy_workflow::events::WorkflowEvent;
use tddy_workflow::progress::ProgressEvent;
use tddy_workflow_recipes::free_prompting::FreePromptingWorkflowHooks;

#[test]
fn free_prompting_hooks_hand_the_runner_an_agent_output_sink_that_reaches_the_presenter() {
    // Given
    let (tx, rx) = mpsc::channel::<WorkflowEvent>();
    let hooks = FreePromptingWorkflowHooks::new(Some(tx));

    // When
    let sink = hooks
        .on_enter_task("prompting", &Context::new())
        .and_then(|sinks| sinks.agent_output)
        .expect("on_enter_task hands the runner an agent output sink");
    sink.emit("streamed output line");

    // Then
    let ev = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("sink emit must deliver WorkflowEvent::AgentOutput to the presenter channel");
    assert!(
        matches!(ev, WorkflowEvent::AgentOutput(ref s) if s == "streamed output line"),
        "expected AgentOutput(\"streamed output line\"), got {:?}",
        ev
    );
}

/// The progress sink is what lets `FastContextBackend` (which has no native CLI stream to parse)
/// surface `ProgressEvent::ToolUse` in the activity pane.
#[test]
fn free_prompting_hooks_hand_the_runner_a_progress_sink_that_reaches_the_presenter() {
    // Given
    let (tx, rx) = mpsc::channel::<WorkflowEvent>();
    let hooks = FreePromptingWorkflowHooks::new(Some(tx));

    // When
    let sink = hooks
        .on_enter_task("prompting", &Context::new())
        .and_then(|sinks| sinks.progress)
        .expect("on_enter_task hands the runner a progress sink");
    sink.emit(&ProgressEvent::ToolUse {
        name: "GLOB".to_string(),
        detail: None,
        input_json: None,
        call_id: None,
    });

    // Then
    let ev = rx
        .recv_timeout(Duration::from_secs(2))
        .expect("sink emit must deliver WorkflowEvent::Progress to the presenter channel");
    assert!(
        matches!(
            ev,
            WorkflowEvent::Progress(ProgressEvent::ToolUse { ref name, .. }) if name == "GLOB"
        ),
        "expected Progress(ToolUse {{ name: \"GLOB\", .. }}), got {:?}",
        ev
    );
}

#[test]
fn hooks_impl_without_sinks_hands_the_runner_none() {
    use std::error::Error;
    use tddy_graph::task::TaskResult;

    struct MinimalHooks;
    impl RunnerHooks for MinimalHooks {
        fn before_task(&self, _: &str, _: &Context) -> Result<(), Box<dyn Error + Send + Sync>> {
            Ok(())
        }
        fn after_task(
            &self,
            _: &str,
            _: &Context,
            _: &TaskResult,
        ) -> Result<(), Box<dyn Error + Send + Sync>> {
            Ok(())
        }
        fn on_error(&self, _: &str, _: &Context, _: &(dyn Error + Send + Sync)) {}
    }

    // When
    let sinks = MinimalHooks.on_enter_task("some_task", &Context::new());

    // Then
    assert!(sinks.is_none(), "default on_enter_task returns no sinks");
}
