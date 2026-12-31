//! `ProviderAcpAgent` — the ACP agent that fronts a model provider, so a model or an assistant in
//! the Models & Agents screen can be chatted with over the same `acp.AcpService` stream the
//! pr-stack chat already uses.
//!
//! The agent speaks ACP on one side and the provider's OpenAI-compatible chat-completions port on
//! the other. It is driven here through the `acp::Agent` trait directly (rather than a full
//! `AgentSideConnection`) so each test pins one behavior; the session updates it emits are captured
//! from the sink it is constructed with.
//!
//! Both sides the agent talks to are **ports**: tool execution (`ToolDispatcher`) names the tools
//! and runs them, and the provider call (`ChatCompletions`, built through
//! `ChatCompletionsFactory`) answers them. The fakes here record what the agent asked for and
//! answer what a test scripts; the production provider client's wire behavior — the bearer
//! header, the transport budget cutting a stalled call off — is the implementation's, tested in
//! `tddy-discovery`. That keeps the agent free of a dependency on it, the same way the
//! `ToolDispatcher` port keeps it free of a tool engine.
//!
//! PRD: docs/ft/web/1-WIP/PRD-2026-08-16-models-and-assistants.md (AC10).

use std::cell::RefCell;
use std::collections::VecDeque;
use std::rc::Rc;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use agent_client_protocol::{self as acp, Agent as _};
use tddy_discovery_api::api::openai::{
    ChatChoice, ChatCompletionRequest, ChatCompletionResponse, ChatCompletions,
    ChatCompletionsFactory, ChatMessage, ToolCall, ToolCallFunction,
};
use tddy_model_registry::provider_agent::{
    ProviderAcpAgent, ProviderAgentConfig, ProviderTool, ToolDispatcher, ToolOutcome,
};
use tddy_testing_commons::wait::eventually;

// ---------------------------------------------------------------------------
// Provider payloads
// ---------------------------------------------------------------------------

/// A plain assistant turn.
fn a_completion_saying_hello() -> ChatMessage {
    ChatMessage::assistant(Some("Ollama here, ready.".to_string()), None)
}

/// A turn in which the model asks for one tool call.
fn a_completion_calling_read() -> ChatMessage {
    ChatMessage::assistant(
        Some(String::new()),
        Some(vec![ToolCall {
            id: "call-1".to_string(),
            call_type: "function".to_string(),
            function: ToolCallFunction {
                name: "Read".to_string(),
                arguments: r#"{"path":"README.md"}"#.to_string(),
            },
        }]),
    )
}

/// What the dispatcher's `Read` produces, and therefore what the model must be shown next.
const README_TOOL_OUTPUT: &str = r##"{"content":"# README"}"##;

/// What the dispatcher reports when `Read` could not run.
const READ_FAILURE: &str = "Read failed: README.md: No such file or directory";

// ---------------------------------------------------------------------------
// Fakes
// ---------------------------------------------------------------------------

/// What one scripted `complete` call answers with.
#[derive(Clone)]
enum ScriptedReply {
    /// The model's next message — plain text or tool calls.
    Message(ChatMessage),
    /// A transport failure: the provider could not be reached or answered unusably.
    Fail(String),
    /// The provider accepted the request and has not answered: the call occupies its whole
    /// transport budget and then reports the stall, the way a real client's request timeout
    /// cuts a hung provider off.
    StalledPastTheBudget,
}

/// The chat-completions port's fake: records every request the agent builds and answers with the
/// scripted replies, in order — repeating the last one once the script runs out.
struct ScriptedChat {
    replies: Mutex<VecDeque<ScriptedReply>>,
    last_reply: Mutex<Option<ScriptedReply>>,
    requests: Mutex<Vec<ChatCompletionRequest>>,
}

impl ScriptedChat {
    fn scripted(replies: Vec<ScriptedReply>) -> Arc<Self> {
        Arc::new(Self {
            replies: Mutex::new(replies.into()),
            last_reply: Mutex::new(None),
            requests: Mutex::new(Vec::new()),
        })
    }

    fn always(reply: ScriptedReply) -> Arc<Self> {
        Self::scripted(vec![reply])
    }

    /// The requests the agent built, as the wire would carry them.
    fn request_bodies(&self) -> Vec<serde_json::Value> {
        self.requests
            .lock()
            .unwrap()
            .iter()
            .map(|request| serde_json::to_value(request).expect("a built request serializes"))
            .collect()
    }

    fn served_requests(&self) -> usize {
        self.requests.lock().unwrap().len()
    }
}

#[async_trait::async_trait]
impl ChatCompletions for ScriptedChat {
    async fn complete(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, Box<dyn std::error::Error + Send + Sync>> {
        self.requests.lock().unwrap().push(request);
        let reply = {
            let mut replies = self.replies.lock().unwrap();
            match replies.pop_front() {
                Some(reply) => {
                    *self.last_reply.lock().unwrap() = Some(reply.clone());
                    reply
                }
                None => self
                    .last_reply
                    .lock()
                    .unwrap()
                    .clone()
                    .expect("a chat scripted with at least one reply"),
            }
        };
        match reply {
            ScriptedReply::Message(message) => Ok(ChatCompletionResponse {
                choices: vec![ChatChoice {
                    message,
                    finish_reason: Some("stop".to_string()),
                }],
                usage: None,
            }),
            ScriptedReply::Fail(error) => Err(error.into()),
            ScriptedReply::StalledPastTheBudget => {
                tokio::time::sleep(A_BUDGET_A_TEST_CAN_OUTLAST).await;
                Err("the provider never answered within its transport budget"
                    .to_string()
                    .into())
            }
        }
    }
}

/// What the agent asked the factory to build, recorded for the tests that pin the config →
/// client plumbing.
#[derive(Debug, Clone, PartialEq, Eq)]
struct BuiltChat {
    base_url: String,
    api_key: Option<String>,
    connect_timeout: Duration,
    request_timeout: Duration,
}

/// The chat-completions factory's fake: records every build and hands out the test's scripted
/// chat. The production factory builds the OpenAI client; its wire behavior is the
/// implementation's, tested in `tddy-discovery`.
struct ScriptedChatFactory {
    chat: Arc<ScriptedChat>,
    built: Mutex<Vec<BuiltChat>>,
}

impl ScriptedChatFactory {
    fn handing_out(chat: Arc<ScriptedChat>) -> Self {
        Self {
            chat,
            built: Mutex::new(Vec::new()),
        }
    }

    fn builds(&self) -> Vec<BuiltChat> {
        self.built.lock().unwrap().clone()
    }
}

#[async_trait::async_trait]
impl ChatCompletionsFactory for ScriptedChatFactory {
    fn for_base_url(
        &self,
        base_url: &str,
        api_key: Option<String>,
        connect_timeout: std::time::Duration,
        request_timeout: std::time::Duration,
    ) -> Arc<dyn ChatCompletions> {
        self.built.lock().unwrap().push(BuiltChat {
            base_url: base_url.to_string(),
            api_key,
            connect_timeout,
            request_timeout,
        });
        Arc::clone(&self.chat) as Arc<dyn ChatCompletions>
    }
}

/// Records what was dispatched and answers with a fixed outcome.
struct RecordingToolDispatcher {
    outcome: ToolOutcome,
    calls: RefCell<Vec<(String, String)>>,
}

/// A dispatcher whose `Read` succeeds and returns the readme.
fn a_dispatcher_reading_the_readme() -> Rc<RecordingToolDispatcher> {
    Rc::new(RecordingToolDispatcher {
        outcome: ToolOutcome::ok(README_TOOL_OUTPUT),
        calls: RefCell::new(Vec::new()),
    })
}

/// A dispatcher whose `Read` fails and says why.
fn a_dispatcher_whose_read_fails() -> Rc<RecordingToolDispatcher> {
    Rc::new(RecordingToolDispatcher {
        outcome: ToolOutcome::failed(READ_FAILURE),
        calls: RefCell::new(Vec::new()),
    })
}

#[async_trait::async_trait(?Send)]
impl ToolDispatcher for RecordingToolDispatcher {
    fn tool_defs(&self) -> Vec<ProviderTool> {
        vec![ProviderTool {
            name: "Read".to_string(),
            description: "Read a file".to_string(),
            input_schema_json: r#"{"type":"object","properties":{"path":{"type":"string"}}}"#
                .to_string(),
        }]
    }

    async fn execute(&self, name: &str, input_json: &str) -> ToolOutcome {
        self.calls
            .borrow_mut()
            .push((name.to_string(), input_json.to_string()));
        self.outcome.clone()
    }
}

/// Collects the session updates the agent emits.
#[derive(Default, Clone)]
struct CapturedUpdates(Rc<RefCell<Vec<acp::SessionUpdate>>>);

impl CapturedUpdates {
    fn agent_text(&self) -> String {
        self.0
            .borrow()
            .iter()
            .filter_map(|u| match u {
                acp::SessionUpdate::AgentMessageChunk(chunk) => match &chunk.content {
                    acp::ContentBlock::Text(text) => Some(text.text.clone()),
                    _ => None,
                },
                _ => None,
            })
            .collect()
    }

    fn tool_call_titles(&self) -> Vec<String> {
        self.0
            .borrow()
            .iter()
            .filter_map(|u| match u {
                acp::SessionUpdate::ToolCall(call) => Some(call.title.clone()),
                _ => None,
            })
            .collect()
    }

    /// The status carried by every `ToolCallUpdate` the agent emitted, in order. An update with no
    /// status would leave the chat pane showing a call that never resolves, so it panics here
    /// rather than being filtered silently out of the assertion.
    fn tool_call_statuses(&self) -> Vec<acp::ToolCallStatus> {
        self.0
            .borrow()
            .iter()
            .filter_map(|u| match u {
                acp::SessionUpdate::ToolCallUpdate(update) => {
                    Some(update.fields.status.unwrap_or_else(|| {
                        panic!("a tool call update carried no status: {update:?}")
                    }))
                }
                _ => None,
            })
            .collect()
    }

    /// The `raw_output` carried by every `ToolCallUpdate`, in order. An update carrying none would
    /// leave a client that mirrors ACP over protobuf with a completed call and no result, so it
    /// panics rather than being filtered silently out of the assertion.
    fn tool_call_raw_outputs(&self) -> Vec<serde_json::Value> {
        self.0
            .borrow()
            .iter()
            .filter_map(|u| match u {
                acp::SessionUpdate::ToolCallUpdate(update) => {
                    Some(update.fields.raw_output.clone().unwrap_or_else(|| {
                        panic!("a tool call update carried no raw_output: {update:?}")
                    }))
                }
                _ => None,
            })
            .collect()
    }
}

// ---------------------------------------------------------------------------
// Fixtures
// ---------------------------------------------------------------------------

/// ACP requires a session cwd. Chatting with a bare model touches no worktree, so any absolute
/// path serves; the agent only forwards it to a tool dispatcher that has one of its own.
const A_SESSION_CWD: &str = "/tmp";

/// The provider endpoint the agent is built for. The scripted chat answers without dialling it —
/// an Ollama-shaped loopback URL nobody is serving is all the config needs to carry.
const A_PROVIDER_BASE_URL: &str = "http://127.0.0.1:11434";

/// Short enough that a stalled provider is reported inside a test run, long enough that a loaded
/// machine's loopback round trip is never mistaken for one. The production default (30 s) is sized
/// for a real model's thinking time, which no test should sit through.
const A_BUDGET_A_TEST_CAN_OUTLAST: Duration = Duration::from_secs(2);

/// How long a test waits for a signal it cannot observe synchronously — a turn reaching the
/// provider, a cancelled turn returning. A ceiling for a broken system, not a prediction.
const A_CEILING_ONLY_A_BROKEN_SYSTEM_REACHES: Duration = Duration::from_secs(10);

fn a_config_for(base_url: &str) -> ProviderAgentConfig {
    ProviderAgentConfig::speaking_to(base_url, "qwen3:32b")
}

fn a_prompt(session_id: &acp::SessionId, text: &str) -> acp::PromptRequest {
    acp::PromptRequest::new(session_id.clone(), vec![acp::ContentBlock::from(text)])
}

/// Build the agent over a dispatcher whose `Read` succeeds, a chat scripted with `replies`, and
/// its update sink.
fn an_agent_scripted(
    config: ProviderAgentConfig,
    replies: Vec<ScriptedReply>,
) -> (
    ProviderAcpAgent,
    CapturedUpdates,
    Rc<RecordingToolDispatcher>,
    Arc<ScriptedChat>,
    ScriptedChatFactory,
) {
    an_agent_dispatching(config, a_dispatcher_reading_the_readme(), replies)
}

/// Build the agent, its update sink, the tool dispatcher it runs tools through, and the chat the
/// factory it was given hands out.
fn an_agent_dispatching(
    config: ProviderAgentConfig,
    tools: Rc<RecordingToolDispatcher>,
    replies: Vec<ScriptedReply>,
) -> (
    ProviderAcpAgent,
    CapturedUpdates,
    Rc<RecordingToolDispatcher>,
    Arc<ScriptedChat>,
    ScriptedChatFactory,
) {
    let chat = ScriptedChat::scripted(replies);
    let factory = ScriptedChatFactory::handing_out(Arc::clone(&chat));
    let updates = CapturedUpdates::default();
    let sink = updates.clone();
    let agent = ProviderAcpAgent::new(
        config,
        tools.clone(),
        Box::new(move |update: acp::SessionUpdate| sink.0.borrow_mut().push(update)),
        &factory,
    );
    (agent, updates, tools, chat, factory)
}

/// Build the agent over a chat answering every turn with `reply`.
fn an_agent_always_replying(
    reply: ScriptedReply,
) -> (
    ProviderAcpAgent,
    CapturedUpdates,
    Rc<RecordingToolDispatcher>,
    Arc<ScriptedChat>,
    ScriptedChatFactory,
) {
    an_agent_scripted(a_config_for(A_PROVIDER_BASE_URL), vec![reply])
}

/// A provider whose first turn asks for a tool call and whose second answers in words — the two
/// halves of one tool round. Replaying a single reply instead would make the "second turn"
/// another tool request, which is a budget-exhaustion test wearing a tool loop's name.
fn a_provider_calling_a_tool_then_answering() -> Vec<ScriptedReply> {
    vec![
        ScriptedReply::Message(a_completion_calling_read()),
        ScriptedReply::Message(a_completion_saying_hello()),
    ]
}

async fn a_started_session(agent: &ProviderAcpAgent) -> acp::SessionId {
    agent
        .initialize(acp::InitializeRequest::new(acp::ProtocolVersion::V1))
        .await
        .expect("initialize the provider agent");
    agent
        .new_session(acp::NewSessionRequest::new(A_SESSION_CWD))
        .await
        .expect("open a session")
        .session_id
}

// ---------------------------------------------------------------------------
// Handshake
// ---------------------------------------------------------------------------

#[tokio::test]
async fn advertises_the_configured_model_as_the_session_default() {
    // Given an agent fronting a provider
    let (agent, _updates, _tools, _chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_saying_hello()));
    agent
        .initialize(acp::InitializeRequest::new(acp::ProtocolVersion::V1))
        .await
        .expect("initialize the provider agent");

    // When
    let session = agent
        .new_session(acp::NewSessionRequest::new(A_SESSION_CWD))
        .await
        .expect("open a session");

    // Then — the model the assistant was built on, not a menu of everything the host has
    let models = session.models.expect("the session's model state");
    assert_eq!(models.current_model_id.to_string(), "qwen3:32b");
}

// ---------------------------------------------------------------------------
// Prompting
// ---------------------------------------------------------------------------

#[tokio::test]
async fn streams_the_providers_completion_as_agent_message_chunks() {
    // Given
    let (agent, updates, _tools, _chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_saying_hello()));
    let session = a_started_session(&agent).await;

    // When
    let response = agent
        .prompt(a_prompt(&session, "Say hello"))
        .await
        .expect("prompt the provider agent");

    // Then
    assert_eq!(updates.agent_text(), "Ollama here, ready.");
    assert_eq!(response.stop_reason, acp::StopReason::EndTurn);
}

#[tokio::test]
async fn sends_the_configured_model_and_the_operators_prompt_to_the_provider() {
    // Given
    let (agent, _updates, _tools, chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_saying_hello()));
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Say hello"))
        .await
        .expect("prompt the provider agent");

    // Then
    let sent = &chat.request_bodies()[0];
    assert_eq!(sent["model"], "qwen3:32b");
    assert_eq!(sent["messages"][0]["role"], "user");
    assert_eq!(sent["messages"][0]["content"], "Say hello");
}

#[tokio::test]
async fn leads_the_conversation_with_the_configured_system_prompt() {
    // Given an assistant carrying a system prompt
    let config = ProviderAgentConfig {
        system_prompt: Some("You read code and answer questions about it.".to_string()),
        ..a_config_for(A_PROVIDER_BASE_URL)
    };
    let (agent, _updates, _tools, chat, _factory) = an_agent_scripted(
        config,
        vec![ScriptedReply::Message(a_completion_saying_hello())],
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "What does this repo do?"))
        .await
        .expect("prompt the provider agent");

    // Then
    let sent = &chat.request_bodies()[0];
    assert_eq!(sent["messages"][0]["role"], "system");
    assert_eq!(
        sent["messages"][0]["content"],
        "You read code and answer questions about it."
    );
}

#[tokio::test]
async fn fails_the_turn_when_the_provider_is_unreachable() {
    // Given a provider the call cannot reach
    let (agent, updates, _tools, _chat, _factory) = an_agent_always_replying(ScriptedReply::Fail(
        "the provider could not be reached".to_string(),
    ));
    let session = a_started_session(&agent).await;

    // When
    let result = agent.prompt(a_prompt(&session, "Say hello")).await;

    // Then — an ACP error, not an empty turn that looks like the model had nothing to say
    assert!(result.is_err(), "expected the prompt to fail");
    assert_eq!(updates.agent_text(), "");
}

#[tokio::test]
async fn hands_the_configured_credential_and_transport_budget_to_the_chat_client() {
    // Given an assistant on a provider that requires a bearer token, under a budget a test
    // can outlast
    let chat = ScriptedChat::always(ScriptedReply::Message(a_completion_saying_hello()));
    let factory = ScriptedChatFactory::handing_out(Arc::clone(&chat));
    let config = ProviderAgentConfig {
        api_key: Some("fw-live-secret".to_string()),
        connect_timeout: A_BUDGET_A_TEST_CAN_OUTLAST,
        request_timeout: A_CEILING_ONLY_A_BROKEN_SYSTEM_REACHES,
        ..a_config_for(A_PROVIDER_BASE_URL)
    };
    let updates = CapturedUpdates::default();
    let sink = updates.clone();
    let _agent = ProviderAcpAgent::new(
        config,
        a_dispatcher_reading_the_readme(),
        Box::new(move |update: acp::SessionUpdate| sink.0.borrow_mut().push(update)),
        &factory,
    );

    // Then — without this every turn is a 401 the operator has to decode, and a provider that
    // stalls wedges the stream forever; the config's credential and budget are what the client
    // is built from
    assert_eq!(
        factory.builds(),
        vec![BuiltChat {
            base_url: A_PROVIDER_BASE_URL.to_string(),
            api_key: Some("fw-live-secret".to_string()),
            connect_timeout: A_BUDGET_A_TEST_CAN_OUTLAST,
            request_timeout: A_CEILING_ONLY_A_BROKEN_SYSTEM_REACHES,
        }]
    );
}

#[tokio::test]
async fn fails_the_turn_when_the_provider_accepts_the_request_and_never_answers() {
    // Given a provider that takes the request and goes quiet, and a chat that will not wait
    // longer than a person would
    let config = ProviderAgentConfig {
        request_timeout: A_BUDGET_A_TEST_CAN_OUTLAST,
        ..a_config_for(A_PROVIDER_BASE_URL)
    };
    let (agent, updates, _tools, chat, _factory) =
        an_agent_scripted(config, vec![ScriptedReply::StalledPastTheBudget]);
    let session = a_started_session(&agent).await;

    // When
    let result = agent.prompt(a_prompt(&session, "Say hello")).await;

    // Then — the turn ends, rather than the chat stream waiting forever with no error at all
    assert!(result.is_err(), "expected the prompt to fail");
    assert_eq!(updates.agent_text(), "");
    assert_eq!(
        chat.served_requests(),
        1,
        "the turn must actually have reached the provider"
    );
}

// ---------------------------------------------------------------------------
// Tools
// ---------------------------------------------------------------------------

#[tokio::test]
async fn offers_the_dispatchers_tools_to_the_provider() {
    // Given
    let (agent, _updates, _tools, chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_saying_hello()));
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the assistant's assigned tools reach the model as function definitions
    let sent = &chat.request_bodies()[0];
    assert_eq!(sent["tools"][0]["function"]["name"], "Read");
}

#[tokio::test]
async fn dispatches_a_tool_call_the_model_asked_for() {
    // Given a provider whose first turn requests a tool call and whose second answers
    let (agent, _updates, tools, _chat, _factory) = an_agent_scripted(
        a_config_for(A_PROVIDER_BASE_URL),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the tool ran once, with the arguments the model supplied
    assert_eq!(
        tools.calls.borrow().clone(),
        vec![("Read".to_string(), r#"{"path":"README.md"}"#.to_string())]
    );
}

#[tokio::test]
async fn shows_the_model_the_tools_result_on_the_next_round() {
    // Given
    let (agent, _updates, _tools, chat, _factory) = an_agent_scripted(
        a_config_for(A_PROVIDER_BASE_URL),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the second round trip carries the tool result, tied to the call the model made
    let rounds = chat.request_bodies();
    assert_eq!(rounds.len(), 2);
    assert_eq!(
        rounds[1]["messages"][2],
        serde_json::json!({
            "role": "tool",
            "content": README_TOOL_OUTPUT,
            "tool_call_id": "call-1",
            "name": "Read",
        })
    );
}

#[tokio::test]
async fn ends_the_turn_with_the_answer_the_model_gave_after_its_tool_ran() {
    // Given
    let (agent, updates, _tools, _chat, _factory) = an_agent_scripted(
        a_config_for(A_PROVIDER_BASE_URL),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    let response = agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the turn completes on the model's words, not on an exhausted budget
    assert_eq!(updates.agent_text(), "Ollama here, ready.");
    assert_eq!(response.stop_reason, acp::StopReason::EndTurn);
}

#[tokio::test]
async fn reports_a_dispatched_tool_call_as_a_completed_acp_tool_call_update() {
    // Given
    let (agent, updates, _tools, _chat, _factory) = an_agent_scripted(
        a_config_for(A_PROVIDER_BASE_URL),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the chat pane renders the call, exactly as it does for a coding backend
    assert_eq!(updates.tool_call_titles(), vec!["Read".to_string()]);
    assert_eq!(
        updates.tool_call_statuses(),
        vec![acp::ToolCallStatus::Completed]
    );
}

#[tokio::test]
async fn reports_what_a_tool_produced_and_not_only_that_it_finished() {
    // Given
    let (agent, updates, _tools, _chat, _factory) = an_agent_scripted(
        a_config_for(A_PROVIDER_BASE_URL),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — carried on `raw_output` as well as `content`, because a client mirroring ACP over
    // protobuf has the former and not the latter
    assert_eq!(
        updates.tool_call_raw_outputs(),
        vec![serde_json::json!({ "content": "# README" })]
    );
}

#[tokio::test]
async fn reports_a_tool_that_failed_as_a_failed_acp_tool_call_update() {
    // Given a dispatcher whose tool cannot run
    let (agent, updates, _tools, _chat, _factory) = an_agent_dispatching(
        a_config_for(A_PROVIDER_BASE_URL),
        a_dispatcher_whose_read_fails(),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the failure is rendered as a failed call, not hidden behind a completed one
    assert_eq!(
        updates.tool_call_statuses(),
        vec![acp::ToolCallStatus::Failed]
    );
}

#[tokio::test]
async fn tells_the_model_a_tool_failed_instead_of_dropping_the_call() {
    // Given a dispatcher whose tool cannot run
    let (agent, _updates, _tools, chat, _factory) = an_agent_dispatching(
        a_config_for(A_PROVIDER_BASE_URL),
        a_dispatcher_whose_read_fails(),
        a_provider_calling_a_tool_then_answering(),
    );
    let session = a_started_session(&agent).await;

    // When
    agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — a failure is information the model gets to act on
    let rounds = chat.request_bodies();
    assert_eq!(rounds[1]["messages"][2]["role"], "tool");
    assert_eq!(rounds[1]["messages"][2]["content"], READ_FAILURE);
}

#[tokio::test]
async fn stops_a_turn_whose_model_keeps_asking_for_tools_past_its_round_budget() {
    // Given a provider that answers every round with the same tool request, forever
    let (agent, _updates, _tools, chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_calling_read()));
    let session = a_started_session(&agent).await;

    // When
    let response = agent
        .prompt(a_prompt(&session, "Read the readme"))
        .await
        .expect("prompt the provider agent");

    // Then — the turn ends on the budget, having cost the ten rounds it is allowed plus the
    // eleventh completion that spent the last of them; never an unbounded loop
    assert_eq!(response.stop_reason, acp::StopReason::MaxTurnRequests);
    assert_eq!(chat.served_requests(), 11);
}

// ---------------------------------------------------------------------------
// Cancellation
// ---------------------------------------------------------------------------

#[tokio::test]
async fn cancelling_a_turn_the_provider_is_still_thinking_about_ends_it_as_cancelled() {
    // The agent holds `Rc` state, so a turn that runs alongside the cancel that interrupts it needs
    // a `LocalSet` — the same shape the daemon's ACP surface gives one stream.
    tokio::task::LocalSet::new()
        .run_until(async {
            // Given a turn in flight against a provider that has not answered
            let (agent, _updates, _tools, chat, _factory) =
                an_agent_always_replying(ScriptedReply::StalledPastTheBudget);
            let agent = Rc::new(agent);
            let session = a_started_session(&agent).await;
            let turn = {
                let agent = Rc::clone(&agent);
                let session = session.clone();
                tokio::task::spawn_local(async move {
                    agent.prompt(a_prompt(&session, "Say hello")).await
                })
            };
            eventually(
                "the turn reaches the provider",
                A_CEILING_ONLY_A_BROKEN_SYSTEM_REACHES,
                || match chat.served_requests() {
                    1 => Ok(()),
                    served => Err(format!("the provider has served {served} requests")),
                },
            )
            .await;

            // When
            agent
                .cancel(acp::CancelNotification::new(session))
                .await
                .expect("cancel the turn");

            // Then — the interrupted turn is what reports the outcome, and it says so
            let response = turn
                .await
                .expect("the cancelled turn must finish")
                .expect("a cancelled turn answers rather than failing");
            assert_eq!(response.stop_reason, acp::StopReason::Cancelled);
        })
        .await;
}

#[tokio::test]
async fn a_cancel_arriving_between_turns_does_not_end_the_next_one() {
    // Given a session with nothing in flight
    let (agent, _updates, _tools, _chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_saying_hello()));
    let session = a_started_session(&agent).await;
    agent
        .cancel(acp::CancelNotification::new(session.clone()))
        .await
        .expect("a cancel with nothing to interrupt is not an error");

    // When the operator prompts afterwards
    let response = agent
        .prompt(a_prompt(&session, "Say hello"))
        .await
        .expect("prompt the provider agent");

    // Then the turn runs normally — a stored cancel would have ended it before it started
    assert_eq!(response.stop_reason, acp::StopReason::EndTurn);
}

#[tokio::test]
async fn cancelling_a_session_that_was_never_opened_is_refused_rather_than_ignored() {
    // Given
    let (agent, _updates, _tools, _chat, _factory) =
        an_agent_always_replying(ScriptedReply::Message(a_completion_saying_hello()));
    a_started_session(&agent).await;

    // When
    let result = agent
        .cancel(acp::CancelNotification::new(acp::SessionId::new(
            "provider-99",
        )))
        .await;

    // Then
    assert_eq!(
        result
            .expect_err("cancelling an unknown session must be an error")
            .message,
        "unknown session provider-99"
    );
}
