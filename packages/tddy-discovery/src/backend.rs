//! `SpecializedAgentBackend: CodingBackend` — multi-turn OpenAI loop producing citations.
//!
//! The backend:
//! - Selects `ToolExecutor::Local` or `::Remote` from `InvokeRequest.remote`.
//! - Calls `OpenAiClient::complete` with the system prompt + user query + tool definitions, then
//!   emits `ProgressEvent::TaskProgress` on `InvokeRequest.progress_sink` marking that turn's
//!   request/response round-trip as complete, with elapsed time — without this, a slow or hung
//!   model request and a finished turn look identical in the activity log (both silent).
//! - Parses the response: if `tool_calls`, emits `ProgressEvent::ToolUse` on
//!   `InvokeRequest.progress_sink` (same mechanism `ClaudeCodeBackend`/`CursorBackend` use to
//!   drive the TUI activity log), then dispatches to the executor and appends tool messages. If
//!   the model instead produced plain text with no tool call and no `<final_answer>` (e.g.
//!   "thinking" prose from a reasoning model), that text streams to
//!   `InvokeRequest.agent_output_sink` — otherwise those turns are silent end-to-end.
//! - Repeats until the response content contains `<final_answer>` or `max_turns` is reached.
//! - Returns `InvokeResponse { output: <citations text> }`.

use async_trait::async_trait;
use tddy_agent_backend_api::api::backend::{CodingBackend, InvokeRequest, InvokeResponse};
use tddy_session_store_api::api::error::BackendError;
use tddy_workflow::ProgressEvent;

use crate::agent_def::SpecializedAgentDef;
use crate::discovery::extract_final_answer;
use crate::openai::{discovery_tool_definitions, ChatCompletionRequest, ChatMessage, OpenAiClient};
use crate::tools::ToolExecutor;

/// Tells the time a model request is measured with; a test moves its own by hand.
type Clock = std::sync::Arc<dyn Fn() -> std::time::Instant + Send + Sync>;

/// A specialized agent's discovery backend — drives the multi-turn model loop for one
/// [`SpecializedAgentDef`].
///
/// Every field comes from the def, which is the whole configuration: there is no default model,
/// no default endpoint and no name of its own to fall back on. A backend that could be built
/// without a def would be a hardcoded agent again, one indirection out (see
/// docs/ft/daemon/session-agent-roster.md § Removing the hardcoded agents).
pub struct SpecializedAgentBackend {
    name: String,
    base_url: String,
    model: String,
    /// The bearer token every call to `base_url` carries. A local endpoint (Ollama, vLLM) needs
    /// none — `None` sends no `Authorization` header at all — while a cloud provider answers 401
    /// to every turn without one.
    api_key: Option<String>,
    max_turns: u32,
    /// The filesystem port the loop's local tools and the request's prompt file are read through.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    clock: Clock,
}

impl SpecializedAgentBackend {
    pub fn from_def(
        def: &SpecializedAgentDef,
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> Self {
        Self {
            name: def.name.clone(),
            base_url: def.base_url.clone(),
            model: def.model.clone(),
            api_key: def.api_key.clone(),
            max_turns: def.max_turns,
            fs,
            clock: std::sync::Arc::new(std::time::Instant::now),
        }
    }
}

fn build_system_message(
    fs: &dyn tddy_fs_contract::Fs,
    request: &InvokeRequest,
) -> Option<ChatMessage> {
    let sp = request
        .system_prompt
        .as_deref()
        .filter(|s| !s.is_empty())
        .map(|s| s.to_string())
        .or_else(|| {
            request
                .system_prompt_path
                .as_ref()
                .and_then(|p| fs.read_to_string(p).ok())
        });
    sp.map(ChatMessage::system)
}

/// Streams a turn's plain-text assistant content (no tool call) to `InvokeRequest.agent_output_sink`
/// — the same mechanism `ClaudeCodeBackend`/`CursorBackend` use for raw text — gated by
/// `InvokeRequest.agent_output`, same as those backends. A no-op for `None`/empty content.
fn emit_agent_output(request: &InvokeRequest, content: Option<&str>) {
    let Some(text) = content.filter(|s| !s.is_empty()) else {
        return;
    };
    if !request.agent_output {
        return;
    }
    if let Some(ref sink) = request.agent_output_sink {
        sink.emit(text);
    }
}

async fn dispatch_tool(executor: &ToolExecutor, tc: &crate::openai::ToolCall) -> String {
    let args: serde_json::Value =
        serde_json::from_str(&tc.function.arguments).unwrap_or(serde_json::Value::Null);

    let result = match tc.function.name.as_str() {
        "READ" => {
            let path = args["path"].as_str().unwrap_or("");
            executor.read(path, None, None).await
        }
        "GLOB" => {
            let pattern = args["pattern"].as_str().unwrap_or("");
            executor.glob(pattern).await
        }
        "GREP" => {
            let pattern = args["pattern"].as_str().unwrap_or("");
            let path = args["path"].as_str();
            executor.grep(pattern, path).await
        }
        unknown => return format!("{{\"error\": \"unknown tool: {unknown}\"}}"),
    };

    match result {
        Ok(output) => output.value.to_string(),
        Err(e) => format!("{{\"error\": \"{e}\"}}"),
    }
}

#[async_trait]
impl CodingBackend for SpecializedAgentBackend {
    fn name(&self) -> &str {
        &self.name
    }

    async fn invoke(&self, request: InvokeRequest) -> Result<InvokeResponse, BackendError> {
        let client = OpenAiClient::new(&self.base_url).api_key(self.api_key.clone());
        let executor = ToolExecutor::from_invoke_request(&request, self.fs.clone());

        let mut messages: Vec<ChatMessage> = Vec::new();
        if let Some(sys) = build_system_message(&*self.fs, &request) {
            messages.push(sys);
        }
        messages.push(ChatMessage::user(request.prompt.clone()));

        let tools = discovery_tool_definitions();
        let mut last_content = String::new();

        for turn in 0..self.max_turns {
            let req = ChatCompletionRequest {
                model: self.model.clone(),
                messages: messages.clone(),
                tools: tools.clone(),
                tool_choice: serde_json::json!("auto"),
                temperature: 0.0,
                max_tokens: None,
            };

            let request_started = (self.clock)();
            let response = client.complete(req).await.map_err(|e| {
                BackendError::InvocationFailed(format!("SpecializedAgentBackend: {e}"))
            })?;
            let request_elapsed = (self.clock)().duration_since(request_started);

            if let Some(ref sink) = request.progress_sink {
                sink.emit(&ProgressEvent::TaskProgress {
                    description: format!(
                        "turn {}/{}: model request complete ({:.1}s)",
                        turn + 1,
                        self.max_turns,
                        request_elapsed.as_secs_f64()
                    ),
                    last_tool: None,
                });
            }

            let choice = response.choices.into_iter().next().ok_or_else(|| {
                BackendError::InvocationFailed("no choices in response".to_string())
            })?;

            let msg = choice.message;

            // Check for final answer in content. Ollama returns `content: ""` (not null) on
            // tool-call-only turns, so both checks below require non-empty content: otherwise
            // a trailing tool-call turn silently clobbers `last_content` back to empty (wiping
            // out real reasoning from an earlier turn), and an empty `<final_answer></final_answer>`
            // block would short-circuit with a blank result instead of continuing the loop.
            if let Some(ref content) = msg.content {
                if let Some(answer) = extract_final_answer(content).filter(|a| !a.is_empty()) {
                    // We have a non-empty final answer — return it.
                    return Ok(InvokeResponse {
                        output: answer.to_string(),
                        exit_code: 0,
                        session_id: None,
                        questions: Vec::new(),
                        raw_stream: None,
                        stderr: None,
                    });
                }
                if !content.trim().is_empty() {
                    last_content = content.clone();
                }
            }

            // If there are tool calls, dispatch them.
            if let Some(ref tool_calls) = msg.tool_calls {
                if tool_calls.is_empty() {
                    emit_agent_output(&request, msg.content.as_deref());
                    messages.push(ChatMessage::assistant(msg.content.clone(), None));
                    continue;
                }

                messages.push(ChatMessage::assistant(
                    msg.content.clone(),
                    msg.tool_calls.clone(),
                ));

                for tc in tool_calls {
                    if let Some(ref sink) = request.progress_sink {
                        sink.emit(&ProgressEvent::ToolUse {
                            name: tc.function.name.clone(),
                            detail: Some(tc.function.arguments.clone()),
                            input_json: Some(tc.function.arguments.clone()),
                            call_id: Some(tc.id.clone()),
                        });
                    }
                    let result_str = dispatch_tool(&executor, tc).await;
                    messages.push(ChatMessage::tool_result(
                        result_str,
                        tc.id.clone(),
                        tc.function.name.clone(),
                    ));
                }
            } else {
                // No tool call and no <final_answer> — the model produced plain text (often
                // "thinking" prose). Without this, these turns are indistinguishable from a
                // hang: a `TaskProgress` line appears, then nothing, for as long as this turn
                // took.
                emit_agent_output(&request, msg.content.as_deref());
                messages.push(ChatMessage::assistant(msg.content.clone(), None));
            }
        }

        // max_turns reached — return whatever we have.
        Ok(InvokeResponse {
            output: last_content,
            exit_code: 0,
            session_id: None,
            questions: Vec::new(),
            raw_stream: None,
            stderr: None,
        })
    }
}

#[cfg(test)]
mod tests {
    //! Integration tests: the specialized-agent multi-turn loop against a mock server.
    //!
    //! Feature: docs/ft/coder/discovery-agent.md (Phase B criteria 7–8)

    use std::sync::{Arc, Mutex};

    use tddy_agent_backend_api::api::backend::{CodingBackend, InvokeRequest};
    use tddy_workflow::sinks::{AgentOutputSink, ProgressSink};
    use tddy_workflow::ProgressEvent;
    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::SpecializedAgentBackend;
    use crate::agent_def::SpecializedAgentDef;

    /// A def naming `model` on `base_url`, with the turn budget the scenario needs. The def is the
    /// backend's whole configuration, so every test states the part of it that matters.
    fn a_def(base_url: impl Into<String>, model: &str, max_turns: u32) -> SpecializedAgentDef {
        SpecializedAgentDef {
            name: "explorer".to_string(),
            label: None,
            model: model.to_string(),
            base_url: base_url.into(),
            api_key: None,
            system_prompt: None,
            system_prompt_path: None,
            tools: Vec::new(),
            max_turns,
            replaces: Vec::new(),
            usage_notes: None,
        }
    }

    fn tool_call_response(tool_name: &str, args: serde_json::Value) -> serde_json::Value {
        serde_json::json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": null,
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": {
                            "name": tool_name,
                            "arguments": args.to_string()
                        }
                    }]
                },
                "finish_reason": "tool_calls"
            }]
        })
    }

    fn final_answer_response(answer: &str) -> serde_json::Value {
        serde_json::json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": format!("Looked at the code.\n<final_answer>\n{answer}\n</final_answer>")
                },
                "finish_reason": "stop"
            }]
        })
    }

    /// A turn with plain assistant text: no `tool_calls`, and no `<final_answer>` block.
    fn plain_text_response(text: &str) -> serde_json::Value {
        serde_json::json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": text
                },
                "finish_reason": "stop"
            }]
        })
    }

    /// The backend reports the name of the def it was built from. A literal here would be a
    /// hardcoded agent: every session running a specialized agent would report the same name
    /// whichever def it actually ran.
    #[test]
    fn reports_the_name_of_the_def_it_was_built_from() {
        // Given
        let mut def = a_def("http://localhost:11434", "qwen2.5-coder:7b", 6);
        def.name = "my-explorer".to_string();

        // When
        let backend = SpecializedAgentBackend::from_def(&def, tddy_fs_testing::disk_fs());

        // Then
        assert_eq!(backend.name(), "my-explorer");
    }

    /// The credential a def carries authenticates every call its backend makes. A backend built
    /// from that def without the key reaches a cloud provider and 401s on every call, which looks
    /// to the operator like a broken assistant rather than a missing header.
    #[tokio::test]
    async fn invoke_authenticates_with_the_credential_the_def_carries() {
        // Given — a mock server that answers anything, so the header is asserted rather than
        // matched, and a def naming it with its credential
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(final_answer_response("src/lib.rs:1-1")),
            )
            .mount(&server)
            .await;
        let mut def = a_def(server.uri(), "accounts/fireworks/models/kimi-k2", 2);
        def.api_key = Some("fw-live-secret".to_string());
        let backend = SpecializedAgentBackend::from_def(&def, tddy_fs_testing::disk_fs());

        // When
        backend
            .invoke(InvokeRequest {
                prompt: "Where is the entry point?".to_string(),
                ..InvokeRequest::default()
            })
            .await
            .expect("invoke must succeed against the mock server");

        // Then
        let sent = server.received_requests().await.expect("recorded requests");
        let authorization = sent[0]
            .headers
            .get("authorization")
            .expect("the request must carry an Authorization header")
            .to_str()
            .expect("an ascii Authorization header");
        assert_eq!(authorization, "Bearer fw-live-secret");
    }

    /// The def's model id must be sent verbatim as the `model` field of the outgoing
    /// `/v1/chat/completions` request body — this is what lets the backend target a locally-served
    /// model tag (e.g. an Ollama model) rather than anything the binary chose for it.
    #[tokio::test]
    async fn invoke_sends_the_configured_model_name_in_the_request_body() {
        // Given — a mock server that immediately returns a final answer
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(final_answer_response("src/lib.rs:1-1")),
            )
            .mount(&server)
            .await;

        let custom_model = "hf.co/mitkox/Qwen2.5-Coder-7B-GGUF:Q4_K_M";
        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), custom_model, 2),
            tddy_fs_testing::disk_fs(),
        );
        let request = InvokeRequest {
            prompt: "Where is the entry point?".to_string(),
            ..InvokeRequest::default()
        };

        // When
        backend
            .invoke(request)
            .await
            .expect("invoke must succeed when the model produces a final answer");

        // Then — the request body's `model` field is the def's tag, verbatim
        let calls = server.received_requests().await.unwrap();
        assert_eq!(calls.len(), 1, "exactly one model call must be made");
        let body: serde_json::Value =
            serde_json::from_slice(&calls[0].body).expect("request body must be valid JSON");
        assert_eq!(
            body["model"].as_str(),
            Some(custom_model),
            "request body must carry the def's model id, verbatim"
        );
    }

    /// Each dispatched tool call must emit a `ProgressEvent::ToolUse` on `InvokeRequest.progress_sink`
    /// — the same mechanism `ClaudeCodeBackend`/`CursorBackend` use to drive the TUI activity log —
    /// so a user running `--agent <their def>` interactively sees tool activity as it happens,
    /// instead of the CLI going silent for the whole multi-turn loop.
    #[tokio::test]
    async fn invoke_emits_a_tool_use_progress_event_for_each_dispatched_tool_call() {
        // Given — a mock server that issues one GLOB tool call, then a final answer
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(tool_call_response(
                "GLOB",
                serde_json::json!({"pattern": "src/**/*.rs"}),
            )))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(final_answer_response("src/lib.rs:1-1")),
            )
            .mount(&server)
            .await;

        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", 6),
            tddy_fs_testing::disk_fs(),
        );
        let recorded: Arc<Mutex<Vec<ProgressEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let recorded_for_sink = recorded.clone();
        let progress_sink = ProgressSink::new(move |ev| {
            recorded_for_sink.lock().unwrap().push(ev.clone());
        });
        let request = InvokeRequest {
            prompt: "Where is the authentication logic?".to_string(),
            progress_sink: Some(progress_sink),
            ..InvokeRequest::default()
        };

        // When
        backend
            .invoke(request)
            .await
            .expect("invoke must succeed when the model produces a final answer");

        // Then — exactly one ToolUse event, naming GLOB with the model's arguments as detail
        // (TaskProgress events also fire per completed request; this test only cares about ToolUse)
        let events = recorded.lock().unwrap();
        let tool_use_events: Vec<_> = events
            .iter()
            .filter(|ev| matches!(ev, ProgressEvent::ToolUse { .. }))
            .collect();
        assert_eq!(
            tool_use_events.len(),
            1,
            "exactly one ToolUse progress event must be emitted; got {events:?}"
        );
        match tool_use_events[0] {
            ProgressEvent::ToolUse { name, detail, .. } => {
                assert_eq!(name, "GLOB", "ToolUse event must name the dispatched tool");
                assert_eq!(
                    detail.as_deref(),
                    Some(r#"{"pattern":"src/**/*.rs"}"#),
                    "ToolUse detail must carry the model's raw tool-call arguments"
                );
            }
            other => panic!("expected ProgressEvent::ToolUse, got {other:?}"),
        }
    }

    /// Each completed model request must emit a `ProgressEvent::TaskProgress` naming the turn
    /// number and the elapsed wall-clock time for that round-trip — without this, a slow/hung
    /// model request and an already-finished turn are indistinguishable in the activity log
    /// (both silent).
    #[tokio::test]
    async fn invoke_emits_a_task_progress_event_with_elapsed_time_after_each_request() {
        // Given — a clock that moves only while the model answers, by 2.5 seconds
        let now = Arc::new(Mutex::new(std::time::Instant::now()));
        let moved_by_the_answer = now.clone();
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(move |_: &wiremock::Request| {
                *moved_by_the_answer.lock().unwrap() += std::time::Duration::from_millis(2500);
                ResponseTemplate::new(200).set_body_json(final_answer_response("src/lib.rs:1-1"))
            })
            .mount(&server)
            .await;

        let mut backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", 6),
            tddy_fs_testing::disk_fs(),
        );
        backend.clock = Arc::new(move || *now.lock().unwrap());
        let recorded: Arc<Mutex<Vec<ProgressEvent>>> = Arc::new(Mutex::new(Vec::new()));
        let recorded_for_sink = recorded.clone();
        let progress_sink = ProgressSink::new(move |ev| {
            recorded_for_sink.lock().unwrap().push(ev.clone());
        });
        let request = InvokeRequest {
            prompt: "Where is the entry point?".to_string(),
            progress_sink: Some(progress_sink),
            ..InvokeRequest::default()
        };

        // When
        backend
            .invoke(request)
            .await
            .expect("invoke must succeed when the model produces a final answer");

        // Then — exactly one TaskProgress event, naming turn 1/6 and the time the answer took
        let events = recorded.lock().unwrap();
        assert_eq!(
            events.len(),
            1,
            "exactly one TaskProgress progress event must be emitted; got {events:?}"
        );
        match &events[0] {
            ProgressEvent::TaskProgress { description, .. } => {
                assert_eq!(description, "turn 1/6: model request complete (2.5s)");
            }
            other => panic!("expected ProgressEvent::TaskProgress, got {other:?}"),
        }
    }

    /// A turn where the model produces plain text — no tool call, no `<final_answer>` (e.g.
    /// "thinking" prose from a reasoning model) — must stream that text to
    /// `InvokeRequest.agent_output_sink`, the same mechanism Claude/Cursor use for raw assistant
    /// text. Without this, such turns are completely silent in the activity log.
    #[tokio::test]
    async fn invoke_streams_plain_text_turns_to_agent_output_sink() {
        // Given — turn 1 is plain text (no tool call, no final answer), turn 2 is the final answer
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(plain_text_response(
                    "Let me think about where docker support might live in this repo.",
                )),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(final_answer_response("src/lib.rs:1-1")),
            )
            .mount(&server)
            .await;

        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", 6),
            tddy_fs_testing::disk_fs(),
        );
        let recorded: Arc<Mutex<Vec<String>>> = Arc::new(Mutex::new(Vec::new()));
        let recorded_for_sink = recorded.clone();
        let agent_output_sink = AgentOutputSink::new(move |s: &str| {
            recorded_for_sink.lock().unwrap().push(s.to_string());
        });
        let request = InvokeRequest {
            prompt: "Where is the entry point?".to_string(),
            agent_output: true,
            agent_output_sink: Some(agent_output_sink),
            ..InvokeRequest::default()
        };

        // When
        backend
            .invoke(request)
            .await
            .expect("invoke must succeed when the model produces a final answer");

        // Then — the plain-text turn's content was streamed verbatim
        let streamed = recorded.lock().unwrap();
        assert_eq!(
            streamed.as_slice(),
            &["Let me think about where docker support might live in this repo.".to_string()],
            "plain-text turn content must stream to agent_output_sink"
        );
    }

    /// The multi-turn loop: mock returns a tool_call on turn 1 and `<final_answer>` on turn 2.
    /// Assert: exactly two model calls were made, the tool was executed between them, and the
    /// output contains the citations from the final answer.
    #[tokio::test]
    async fn invoke_runs_the_multi_turn_loop_until_final_answer() {
        // Given — two sequential responses from the model
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(tool_call_response(
                "GLOB",
                serde_json::json!({"pattern": "src/**/*.rs"}),
            )))
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(final_answer_response(
                    "src/auth.rs:1-50\nsrc/auth/mod.rs:1-30",
                )),
            )
            .mount(&server)
            .await;

        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", 6),
            tddy_fs_testing::disk_fs(),
        );
        let request = InvokeRequest {
            prompt: "Where is the authentication logic?".to_string(),
            ..InvokeRequest::default()
        };

        // When
        let response = backend
            .invoke(request)
            .await
            .expect("invoke must succeed when the model produces a final answer");

        // Then — the output contains the citations from <final_answer>
        assert!(
            response.output.contains("src/auth.rs:1-50"),
            "output must contain citations from <final_answer>; got: {:?}",
            response.output
        );

        // And — exactly 2 model calls were made (1 tool call turn + 1 final answer turn)
        let calls = server.received_requests().await.unwrap();
        assert_eq!(
            calls.len(),
            2,
            "the loop must make exactly 2 model calls (tool call + final answer)"
        );
    }

    /// When `max_turns` is reached with no `<final_answer>`, the loop terminates and returns
    /// a defined result (not an infinite loop, not a panic).
    #[tokio::test]
    async fn invoke_stops_at_max_turns_when_no_final_answer() {
        // Given — mock always returns a tool_call (no final_answer ever)
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(tool_call_response(
                "GLOB",
                serde_json::json!({"pattern": "**/*.rs"}),
            )))
            .mount(&server)
            .await;

        let max_turns = 3u32;
        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", max_turns),
            tddy_fs_testing::disk_fs(),
        );
        let request = InvokeRequest {
            prompt: "Find all Rust files".to_string(),
            ..InvokeRequest::default()
        };

        // When
        let result = backend.invoke(request).await;

        // Then — invoke returns Ok (partial output) after exhausting max_turns; does not loop forever
        assert!(
            result.is_ok(),
            "invoke must return Ok when max_turns is reached; got: {:?}",
            result.err()
        );

        // And — exactly max_turns model calls were made (one per loop iteration)
        let call_count = server.received_requests().await.unwrap().len();
        assert_eq!(
            call_count, max_turns as usize,
            "the loop must make exactly max_turns model calls; made {call_count}"
        );
    }

    /// A tool-call turn's `content` field, matching Ollama's OpenAI-compatible response shape,
    /// is `""` (empty string), not `null`.
    fn tool_call_response_with_empty_content(
        tool_name: &str,
        args: serde_json::Value,
    ) -> serde_json::Value {
        serde_json::json!({
            "choices": [{
                "message": {
                    "role": "assistant",
                    "content": "",
                    "tool_calls": [{
                        "id": "call_1",
                        "type": "function",
                        "function": {
                            "name": tool_name,
                            "arguments": args.to_string()
                        }
                    }]
                },
                "finish_reason": "tool_calls"
            }]
        })
    }

    /// Ollama returns `content: ""` (empty string, not `null`) on tool-call-only turns. When
    /// `max_turns` is reached, the fallback output must be the last *meaningful* plain-text turn,
    /// not clobbered back to empty by a later tool-call turn's empty content.
    #[tokio::test]
    async fn invoke_preserves_last_meaningful_content_across_a_trailing_tool_call_turn() {
        // Given — turn 1 is substantial plain text, turn 2 is a tool call with empty content
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(plain_text_response(
                    "Docker support looks like it lives under packages/tddy-build-docker.",
                )),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(
                tool_call_response_with_empty_content(
                    "GLOB",
                    serde_json::json!({"pattern": "**/*docker*"}),
                ),
            ))
            .mount(&server)
            .await;

        let max_turns = 2u32;
        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", max_turns),
            tddy_fs_testing::disk_fs(),
        );
        let request = InvokeRequest {
            prompt: "Where is docker support implemented?".to_string(),
            ..InvokeRequest::default()
        };

        // When
        let response = backend
            .invoke(request)
            .await
            .expect("invoke must return Ok when max_turns is reached");

        // Then — the fallback output is turn 1's text, not clobbered to empty by turn 2
        assert_eq!(
            response.output, "Docker support looks like it lives under packages/tddy-build-docker.",
            "max-turns fallback must preserve the last non-empty content, not the trailing \
             tool-call turn's empty content"
        );
    }

    /// An empty `<final_answer></final_answer>` block must not be treated as a real answer —
    /// otherwise the loop returns a blank result and discards all prior reasoning/tool work
    /// instead of continuing toward a genuine answer.
    #[tokio::test]
    async fn invoke_does_not_treat_an_empty_final_answer_block_as_a_real_answer() {
        // Given — turn 1 has an empty <final_answer> block, turn 2 has a real one
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(plain_text_response(
                    "Let me check.\n<final_answer>\n</final_answer>",
                )),
            )
            .up_to_n_times(1)
            .mount(&server)
            .await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200).set_body_json(final_answer_response("src/lib.rs:1-1")),
            )
            .mount(&server)
            .await;

        let backend = SpecializedAgentBackend::from_def(
            &a_def(server.uri(), "qwen2.5-coder:7b", 6),
            tddy_fs_testing::disk_fs(),
        );
        let request = InvokeRequest {
            prompt: "Where is the entry point?".to_string(),
            ..InvokeRequest::default()
        };

        // When
        let response = backend
            .invoke(request)
            .await
            .expect("invoke must succeed once the model produces a real final answer");

        // Then — the loop continued past the empty final_answer and returned the real one
        assert_eq!(
            response.output, "src/lib.rs:1-1",
            "an empty <final_answer> block must not short-circuit the loop with a blank result"
        );
        let calls = server.received_requests().await.unwrap();
        assert_eq!(
            calls.len(),
            2,
            "the loop must continue past the empty final_answer to a second turn"
        );
    }
}
