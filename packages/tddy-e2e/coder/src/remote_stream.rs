//! One `tddy.v1.TddyRemote/Stream` call, whichever transport carries it.

use tddy_e2e_wire::remote::{client_message, server_message, WorkflowComplete};

/// The two directions of the call: intents to the program, events from it.
#[derive(Debug)]
pub struct RemoteStream {}

impl RemoteStream {
    /// Sends one intent.
    pub async fn send(&mut self, intent: client_message::Intent) {
        // TODO(e2e-rigs coder-rig): implement
        todo!("send {intent:?}")
    }

    /// Sends the feature input the program waits for.
    pub async fn submit_feature(&mut self, text: &str) {
        // TODO(e2e-rigs coder-rig): implement
        todo!("submit {text}")
    }

    /// The next event. Panics, naming what it waited for, when none arrives in time or the program ends the call.
    pub async fn next_event(&mut self) -> server_message::Event {
        // TODO(e2e-rigs coder-rig): implement
        todo!("receive an event")
    }

    /// Waits for the program to start a goal and returns its name.
    pub async fn started_goal(&mut self) -> String {
        // TODO(e2e-rigs coder-rig): implement
        todo!("wait for GoalStarted")
    }

    /// Waits until the program asks for a feature input.
    pub async fn wait_for_feature_input(&mut self) {
        // TODO(e2e-rigs coder-rig): implement
        todo!("wait for ModeChanged(FeatureInput)")
    }

    /// Answers every question with its first option and approves every document until the workflow completes.
    pub async fn answer_first_options_until_complete(&mut self) -> WorkflowRun {
        // TODO(e2e-rigs coder-rig): implement
        todo!("drive the workflow to WorkflowComplete")
    }
}

/// What a remote client saw of one workflow.
#[derive(Debug, Clone, PartialEq)]
pub struct WorkflowRun {
    /// The goals started, in order.
    pub goals: Vec<String>,
    /// The headers of the questions asked, in order.
    pub questions: Vec<String>,
    /// The state transitions as `(from, to)`, in order.
    pub transitions: Vec<(String, String)>,
    /// How it ended.
    pub outcome: WorkflowComplete,
}
