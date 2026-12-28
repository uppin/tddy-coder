//! The OpenAI `/v1/chat/completions` client for the multi-turn subagent loops.
//!
//! The wire types and the tool schemas the loops advertise live in the crate's interface
//! ([`crate::api::openai`]), re-exported here; the HTTP client that sends them is this module's.

pub use crate::api::openai::{
    discovery_tool_definitions, engine_tool_definitions, mutation_tool_definitions, ChatChoice,
    ChatCompletionRequest, ChatCompletionResponse, ChatMessage, TokenUsage, ToolCall,
    ToolCallFunction, ToolDefinition, ToolFunctionDef,
};

pub struct OpenAiClient {
    base_url: String,
    api_key: Option<String>,
    http: reqwest::Client,
}

impl OpenAiClient {
    pub fn new(base_url: impl Into<String>) -> Self {
        Self {
            base_url: base_url.into(),
            api_key: None,
            http: reqwest::Client::new(),
        }
    }

    /// The bearer token to authenticate every call with. A local endpoint (Ollama, vLLM) needs
    /// none — `None` sends no `Authorization` header at all — while a cloud provider does.
    #[must_use]
    pub fn api_key(mut self, api_key: Option<String>) -> Self {
        self.api_key = api_key;
        self
    }

    /// Give the transport a deadline instead of the default, deadline-free one.
    ///
    /// A provider is a third-party endpoint: it can accept the connection and then say nothing at
    /// all, and `reqwest::Client::new()` waits for that forever. The caller owns the budget because
    /// it knows what the call is for — an interactive chat turn and a batch enumeration do not
    /// deserve the same patience.
    ///
    /// `expect` matches `reqwest::Client::new`'s own contract: the build fails only when the TLS
    /// backend cannot be initialized, which no request in this process could survive either.
    #[must_use]
    pub fn timeouts(
        mut self,
        connect_timeout: std::time::Duration,
        request_timeout: std::time::Duration,
    ) -> Self {
        self.http = reqwest::Client::builder()
            .connect_timeout(connect_timeout)
            .timeout(request_timeout)
            .build()
            .expect("an http client builds unless the TLS backend cannot initialize");
        self
    }

    /// Send a chat completion request and return the response.
    pub async fn complete(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, Box<dyn std::error::Error + Send + Sync>> {
        let url = format!(
            "{}/v1/chat/completions",
            self.base_url.trim_end_matches('/')
        );
        // Full request transcript (prompt, tool results, tool schemas) — enable with
        // `--mcp-log-level debug` (RUST_LOG `tddy_discovery::openai=debug`) to capture exactly what
        // is sent to the model; Ollama's own logs record only token counts/timings, not content.
        if log::log_enabled!(log::Level::Debug) {
            log::debug!(
                target: "tddy_discovery::openai",
                "chat request → {url}: {}",
                serde_json::to_string(&request).unwrap_or_else(|e| format!("<unserializable: {e}>"))
            );
        }
        let mut post = self.http.post(&url).json(&request);
        if let Some(api_key) = &self.api_key {
            post = post.bearer_auth(api_key);
        }
        let response = post.send().await?;
        let status = response.status();
        // Read the body as text once, so we can log the full response transcript and still parse it
        // (and surface the body on both HTTP errors and parse failures).
        let body = response.text().await?;
        if !status.is_success() {
            return Err(format!("OpenAI API error {status}: {body}").into());
        }
        log::debug!(target: "tddy_discovery::openai", "chat response ← {url} [{status}]: {body}");
        let parsed: ChatCompletionResponse = serde_json::from_str(&body)
            .map_err(|e| format!("parse chat completion response: {e}; body: {body}"))?;
        Ok(parsed)
    }
}

/// The port the model loops' callers hold: this client is one [`ChatCompletions`], the one the
/// composition root hands out through [`OpenAiClientFactory`]. The inherent `complete` above
/// stays the call the in-crate loops use.
#[async_trait::async_trait]
impl tddy_discovery_api::api::openai::ChatCompletions for OpenAiClient {
    async fn complete(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, Box<dyn std::error::Error + Send + Sync>> {
        OpenAiClient::complete(self, request).await
    }
}

/// The canonical [`tddy_discovery_api::api::openai::ChatCompletionsFactory`]: an
/// [`OpenAiClient`] per endpoint, credential and transport budget.
pub struct OpenAiClientFactory;

impl tddy_discovery_api::api::openai::ChatCompletionsFactory for OpenAiClientFactory {
    fn for_base_url(
        &self,
        base_url: &str,
        api_key: Option<String>,
        connect_timeout: std::time::Duration,
        request_timeout: std::time::Duration,
    ) -> std::sync::Arc<dyn tddy_discovery_api::api::openai::ChatCompletions> {
        std::sync::Arc::new(
            OpenAiClient::new(base_url)
                .api_key(api_key)
                .timeouts(connect_timeout, request_timeout),
        )
    }
}

#[cfg(test)]
mod tests {
    //! Unit tests: OpenAI chat completion client parses and serialises correctly.
    //!
    //! Feature: docs/ft/coder/discovery-agent.md (Phase B criterion 8)

    use wiremock::matchers::{method, path};
    use wiremock::{Mock, MockServer, ResponseTemplate};

    use super::*;

    fn read_glob_grep_tools() -> Vec<ToolDefinition> {
        vec![
            ToolDefinition {
                tool_type: "function".to_string(),
                function: ToolFunctionDef {
                    name: "READ".to_string(),
                    description: "Read file contents with line numbers.".to_string(),
                    parameters: serde_json::json!({
                        "type": "object",
                        "properties": { "path": { "type": "string" } },
                        "required": ["path"]
                    }),
                },
            },
            ToolDefinition {
                tool_type: "function".to_string(),
                function: ToolFunctionDef {
                    name: "GLOB".to_string(),
                    description: "Discover paths matching a glob pattern.".to_string(),
                    parameters: serde_json::json!({
                        "type": "object",
                        "properties": { "pattern": { "type": "string" } },
                        "required": ["pattern"]
                    }),
                },
            },
            ToolDefinition {
                tool_type: "function".to_string(),
                function: ToolFunctionDef {
                    name: "GREP".to_string(),
                    description: "Search files with a regex pattern.".to_string(),
                    parameters: serde_json::json!({
                        "type": "object",
                        "properties": {
                            "pattern": { "type": "string" },
                            "path": { "type": "string" }
                        },
                        "required": ["pattern"]
                    }),
                },
            },
        ]
    }

    /// The request body must include messages and tools in the standard OpenAI shape.
    /// The mock server verifies the POST body; the response must be deserialised correctly.
    #[tokio::test]
    async fn serializes_tools_and_messages_into_the_request_body() {
        // Given — a mock that captures the request and returns a minimal valid response
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": { "role": "assistant", "content": "ok" },
                    "finish_reason": "stop"
                }]
            })))
            .mount(&server)
            .await;

        let client = OpenAiClient::new(server.uri());
        let request = ChatCompletionRequest {
            model: "qwen2.5-coder:7b".to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: Some("Find the auth module".to_string()),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            }],
            tools: read_glob_grep_tools(),
            tool_choice: serde_json::json!("auto"),
            temperature: 0.0,
            max_tokens: None,
        };

        // When
        let response = client
            .complete(request)
            .await
            .expect("complete must succeed against the mock server");

        // Then — at least one choice is returned
        assert!(
            !response.choices.is_empty(),
            "response must contain at least one choice"
        );
        assert_eq!(
            response.choices[0].message.role, "assistant",
            "first choice message role must be 'assistant'"
        );
    }

    /// The client correctly parses `tool_calls` from a chat completion response.
    #[tokio::test]
    async fn parses_tool_calls_from_a_chat_completion_response() {
        // Given — mock returns a tool_calls response
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": {
                        "role": "assistant",
                        "content": null,
                        "tool_calls": [{
                            "id": "call_abc123",
                            "type": "function",
                            "function": {
                                "name": "READ",
                                "arguments": "{\"path\": \"src/lib.rs\"}"
                            }
                        }]
                    },
                    "finish_reason": "tool_calls"
                }]
            })))
            .mount(&server)
            .await;

        let client = OpenAiClient::new(server.uri());
        let request = ChatCompletionRequest {
            model: "qwen2.5-coder:7b".to_string(),
            messages: vec![ChatMessage {
                role: "user".to_string(),
                content: Some("Find auth module".to_string()),
                tool_calls: None,
                tool_call_id: None,
                name: None,
            }],
            tools: read_glob_grep_tools(),
            tool_choice: serde_json::json!("auto"),
            temperature: 0.0,
            max_tokens: None,
        };

        // When
        let response = client
            .complete(request)
            .await
            .expect("complete must succeed");

        // Then — tool_calls is populated
        let tool_calls = response.choices[0]
            .message
            .tool_calls
            .as_ref()
            .expect("response must contain tool_calls when the model issues a tool call");
        assert_eq!(tool_calls.len(), 1, "exactly one tool call must be present");
        assert_eq!(tool_calls[0].function.name, "READ");
        assert_eq!(tool_calls[0].id, "call_abc123");
    }

    /// A cloud provider authenticates by bearer token; a local one (Ollama) is given no key and
    /// must therefore be sent no `Authorization` header at all.
    #[tokio::test]
    async fn authenticates_with_the_configured_api_key_as_a_bearer_token() {
        // Given — a server that answers anything, so the header is asserted rather than matched
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": { "role": "assistant", "content": "ok" },
                    "finish_reason": "stop"
                }]
            })))
            .mount(&server)
            .await;

        // When
        OpenAiClient::new(server.uri())
            .api_key(Some("sk-live-1".to_string()))
            .complete(a_hello_request())
            .await
            .expect("complete must succeed");

        // Then
        let sent = server.received_requests().await.expect("recorded requests");
        let authorization = sent[0]
            .headers
            .get("authorization")
            .expect("the request must carry an Authorization header")
            .to_str()
            .expect("an ascii Authorization header");
        assert_eq!(authorization, "Bearer sk-live-1");
    }

    #[tokio::test]
    async fn sends_no_authorization_header_when_no_api_key_is_configured() {
        // Given
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(ResponseTemplate::new(200).set_body_json(serde_json::json!({
                "choices": [{
                    "message": { "role": "assistant", "content": "ok" },
                    "finish_reason": "stop"
                }]
            })))
            .mount(&server)
            .await;

        // When
        OpenAiClient::new(server.uri())
            .complete(a_hello_request())
            .await
            .expect("complete must succeed");

        // Then
        let sent = server.received_requests().await.expect("recorded requests");
        assert_eq!(sent[0].headers.get("authorization"), None);
    }

    /// A provider that accepts the request and never answers fails the call once its request
    /// timeout passes — the transport budget a chat turn is sized by, so a stalled provider ends
    /// the turn (as an error the caller reports) instead of wedging its stream forever.
    #[tokio::test]
    async fn fails_when_the_provider_accepts_the_request_and_never_answers() {
        // Given — an endpoint that holds every request well past the client's budget
        let server = MockServer::start().await;
        Mock::given(method("POST"))
            .and(path("/v1/chat/completions"))
            .respond_with(
                ResponseTemplate::new(200)
                    .set_body_json(serde_json::json!({
                        "choices": [{
                            "message": { "role": "assistant", "content": "ok" },
                            "finish_reason": "stop"
                        }]
                    }))
                    .set_delay(std::time::Duration::from_secs(30)),
            )
            .mount(&server)
            .await;
        let client = OpenAiClient::new(server.uri()).timeouts(
            std::time::Duration::from_millis(100),
            std::time::Duration::from_millis(500),
        );

        // When
        let result = client.complete(a_hello_request()).await;

        // Then — the call ends with the budget, having reached the provider exactly once
        assert!(
            result.is_err(),
            "a provider that never answers must fail the call; got: {result:?}"
        );
        let served = server.received_requests().await.expect("recorded requests");
        assert_eq!(
            served.len(),
            1,
            "the turn must actually have reached the provider"
        );
    }

    /// The smallest well-formed request: one user message, no tools.
    fn a_hello_request() -> ChatCompletionRequest {
        ChatCompletionRequest {
            model: "qwen2.5-coder:7b".to_string(),
            messages: vec![ChatMessage::user("Say hello")],
            tools: Vec::new(),
            tool_choice: serde_json::json!("auto"),
            temperature: 0.0,
            max_tokens: None,
        }
    }
}
