//! One `tddy.v1.TddyRemote/Stream` call, whichever transport carries it.

use std::time::Duration;

use prost::Message;
use tokio::sync::mpsc;
use tokio::time::timeout;

use tddy_e2e_wire::remote::{
    app_mode_proto, client_message, server_message, AnswerMultiSelect, AnswerSelect, AppModeProto,
    ApproveSessionDocument, ClientMessage, ServerMessage, SubmitFeatureInput, WorkflowComplete,
};

use crate::stdio::Call;

/// How long the program may stay silent before a wait fails. Bounded per event, never a fixed sleep.
const EVENT_TIMEOUT: Duration = Duration::from_secs(10);
pub(crate) const CHANNEL_CAPACITY: usize = 64;

/// The two directions of the call: intents to the program, events from it.
#[derive(Debug)]
pub struct RemoteStream {
    intents: mpsc::Sender<ClientMessage>,
    events: mpsc::Receiver<Result<ServerMessage, String>>,
}

impl RemoteStream {
    /// The call over gRPC: `intents` is the request stream, `stream` the server's.
    pub(crate) fn over_grpc(
        intents: mpsc::Sender<ClientMessage>,
        mut stream: tonic::Streaming<ServerMessage>,
    ) -> Self {
        let (sink, events) = mpsc::channel(CHANNEL_CAPACITY);
        tokio::spawn(async move {
            loop {
                let item = match stream.message().await {
                    Ok(Some(message)) => Ok(message),
                    Ok(None) => return,
                    Err(status) => Err(status.to_string()),
                };
                let failed = item.is_err();
                if sink.send(item).await.is_err() || failed {
                    return;
                }
            }
        });
        Self { intents, events }
    }

    /// The call over the program's stdio: every intent is encoded as a request, every response decoded as an event.
    pub(crate) fn over_stdio(call: Call) -> Self {
        let Call {
            requests,
            mut responses,
        } = call;
        let (intents, mut outgoing) = mpsc::channel::<ClientMessage>(CHANNEL_CAPACITY);
        let (sink, events) = mpsc::channel(CHANNEL_CAPACITY);
        tokio::spawn(async move {
            while let Some(intent) = outgoing.recv().await {
                if requests.send(intent.encode_to_vec()).await.is_err() {
                    return;
                }
            }
        });
        tokio::spawn(async move {
            while let Some(item) = responses.recv().await {
                let item = match item {
                    Ok(bytes) => ServerMessage::decode(bytes.as_slice())
                        .map_err(|error| format!("an undecodable event: {error}")),
                    Err(error) => Err(error),
                };
                let failed = item.is_err();
                if sink.send(item).await.is_err() || failed {
                    return;
                }
            }
        });
        Self { intents, events }
    }

    /// Sends one intent.
    pub async fn send(&mut self, intent: client_message::Intent) {
        let message = ClientMessage {
            intent: Some(intent),
        };
        if self.intents.send(message).await.is_err() {
            panic!("the call is closed: the intent was not sent");
        }
    }

    /// Sends the feature input the program waits for.
    pub async fn submit_feature(&mut self, text: &str) {
        self.send(client_message::Intent::SubmitFeatureInput(
            SubmitFeatureInput {
                text: text.to_string(),
            },
        ))
        .await;
    }

    /// The next event. Panics, naming what it waited for, when none arrives in time or the program ends the call.
    pub async fn next_event(&mut self) -> server_message::Event {
        self.until("an event", |event| Some(event.clone())).await
    }

    /// Waits for the program to start a goal and returns its name.
    pub async fn started_goal(&mut self) -> String {
        self.until("GoalStarted", |event| match event {
            server_message::Event::GoalStarted(started) => Some(started.goal.clone()),
            _ => None,
        })
        .await
    }

    /// Waits until the program asks for a feature input.
    pub async fn wait_for_feature_input(&mut self) {
        self.until("ModeChanged(FeatureInput)", |event| match event {
            server_message::Event::ModeChanged(changed)
                if is_feature_input(changed.mode.as_ref()) =>
            {
                Some(())
            }
            _ => None,
        })
        .await
    }

    /// Answers every question with its first option and approves every document until the workflow completes.
    pub async fn answer_first_options_until_complete(&mut self) -> WorkflowRun {
        let mut run = WorkflowRun {
            goals: Vec::new(),
            questions: Vec::new(),
            transitions: Vec::new(),
            outcome: WorkflowComplete::default(),
        };
        loop {
            match self.next_event().await {
                server_message::Event::ModeChanged(changed) => {
                    self.answer_first_option(changed.mode, &mut run).await
                }
                server_message::Event::GoalStarted(started) => run.goals.push(started.goal),
                server_message::Event::StateChanged(change) => {
                    run.transitions.push((change.from, change.to))
                }
                server_message::Event::WorkflowComplete(complete) => {
                    run.outcome = complete;
                    return run;
                }
                _ => {}
            }
        }
    }

    async fn answer_first_option(&mut self, mode: Option<AppModeProto>, run: &mut WorkflowRun) {
        use app_mode_proto::Variant;
        let Some(variant) = mode.and_then(|mode| mode.variant) else {
            return;
        };
        match variant {
            Variant::Select(select) => {
                run.questions.push(question_header(select.question));
                self.send(client_message::Intent::AnswerSelect(AnswerSelect {
                    index: 0,
                }))
                .await;
            }
            Variant::MultiSelect(multi) => {
                run.questions.push(question_header(multi.question));
                self.send(client_message::Intent::AnswerMultiSelect(
                    AnswerMultiSelect {
                        indices: vec![0],
                        other: String::new(),
                    },
                ))
                .await;
            }
            Variant::DocumentReview(_) => {
                self.send(client_message::Intent::ApproveSessionDocument(
                    ApproveSessionDocument {},
                ))
                .await;
            }
            _ => {}
        }
    }

    /// The next event `found` accepts, with what it takes from it. Every event before it is skipped.
    async fn until<T>(
        &mut self,
        waiting_for: &str,
        mut found: impl FnMut(&server_message::Event) -> Option<T>,
    ) -> T {
        loop {
            let message = self.next_message(waiting_for).await;
            if let Some(value) = message.event.as_ref().and_then(&mut found) {
                return value;
            }
        }
    }

    async fn next_message(&mut self, waiting_for: &str) -> ServerMessage {
        let item = match timeout(EVENT_TIMEOUT, self.events.recv()).await {
            Ok(item) => item,
            Err(_) => panic!("waited {EVENT_TIMEOUT:?} for {waiting_for}"),
        };
        match item {
            Some(Ok(message)) => message,
            Some(Err(error)) => panic!("the call failed while waiting for {waiting_for}: {error}"),
            None => panic!("the program ended the call while waiting for {waiting_for}"),
        }
    }
}

fn is_feature_input(mode: Option<&AppModeProto>) -> bool {
    matches!(
        mode.and_then(|mode| mode.variant.as_ref()),
        Some(app_mode_proto::Variant::FeatureInput(_))
    )
}

fn question_header(question: Option<tddy_e2e_wire::remote::ClarificationQuestionProto>) -> String {
    question.expect("a question carries its question").header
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
