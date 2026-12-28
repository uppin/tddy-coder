//! The OpenAI `/v1/chat/completions` wire types and the tool schemas the subagent loops
//! advertise.
//!
//! The HTTP client that sends these is the implementation's (`OpenAiClient`), re-exported at the
//! old path; everything here is the vocabulary a caller reads or builds.

use serde::{Deserialize, Serialize};

/// Token usage for one model call, normalized from the OpenAI/Ollama `usage` object
/// (`prompt_tokens` → input, `completion_tokens` → output).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct TokenUsage {
    pub input_tokens: u64,
    pub output_tokens: u64,
}

impl TokenUsage {
    /// Total tokens billed for the call — input plus output.
    pub fn total(&self) -> u64 {
        self.input_tokens + self.output_tokens
    }
}

impl std::ops::Add for TokenUsage {
    type Output = TokenUsage;

    fn add(self, other: TokenUsage) -> TokenUsage {
        TokenUsage {
            input_tokens: self.input_tokens + other.input_tokens,
            output_tokens: self.output_tokens + other.output_tokens,
        }
    }
}

/// A message in the conversation history.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ChatMessage {
    pub role: String,
    pub content: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_calls: Option<Vec<ToolCall>>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub tool_call_id: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub name: Option<String>,
}

impl ChatMessage {
    pub fn user(content: impl Into<String>) -> Self {
        Self {
            role: "user".to_string(),
            content: Some(content.into()),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    pub fn system(content: impl Into<String>) -> Self {
        Self {
            role: "system".to_string(),
            content: Some(content.into()),
            tool_calls: None,
            tool_call_id: None,
            name: None,
        }
    }

    pub fn assistant(content: Option<String>, tool_calls: Option<Vec<ToolCall>>) -> Self {
        Self {
            role: "assistant".to_string(),
            content,
            tool_calls,
            tool_call_id: None,
            name: None,
        }
    }

    pub fn tool_result(content: String, tool_call_id: String, name: String) -> Self {
        Self {
            role: "tool".to_string(),
            content: Some(content),
            tool_calls: None,
            tool_call_id: Some(tool_call_id),
            name: Some(name),
        }
    }
}

/// A single tool call returned by the model.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCall {
    pub id: String,
    #[serde(rename = "type")]
    pub call_type: String,
    pub function: ToolCallFunction,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolCallFunction {
    pub name: String,
    pub arguments: String,
}

/// Tool definition sent to the model (READ/GLOB/GREP).
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolDefinition {
    #[serde(rename = "type")]
    pub tool_type: String,
    pub function: ToolFunctionDef,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct ToolFunctionDef {
    pub name: String,
    pub description: String,
    pub parameters: serde_json::Value,
}

/// The READ/GLOB/GREP tool schemas sent to the model on every turn — shared by the one-shot
/// backend and the stateful session, the two turn loops that talk to an OpenAI-compatible
/// endpoint. Deliberately read-only: the mutation tools live in [`mutation_tool_definitions`] so
/// a loop that advertises this whole set unfiltered can never advertise them.
pub fn discovery_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "READ".to_string(),
                description: "Read a file and return its contents with line numbers. The WHOLE \
                    file comes back unless you choose a window: `offset` and `limit` are yours \
                    to set, and nothing is trimmed on your behalf. Every result carries \
                    `total_lines` (the file's real length) and `truncated` (whether lines follow \
                    your window), so when you take a window of a large file, advance `offset` by \
                    your `limit` to read the next one. Repeating a window returns the same lines."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to read." },
                        "offset": {
                            "type": "integer",
                            "description": "0-based line to start reading from. Default 0. To \
                                continue after a truncated read, set this to the previous \
                                offset plus the previous limit."
                        },
                        "limit": {
                            "type": "integer",
                            "description": "How many lines to return. Default: every line from \
                                `offset` to the end of the file. Set it only when you want part \
                                of a large file rather than all of it."
                        }
                    },
                    "required": ["path"]
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "GLOB".to_string(),
                description: "Return file paths matching a glob pattern. Long match sets are \
                    truncated to a path cap; narrow the pattern, or ask for a different window \
                    with limit."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string", "description": "Glob pattern." },
                        "limit": {
                            "type": "integer",
                            "description": "Maximum number of paths to return."
                        }
                    },
                    "required": ["pattern"]
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "GREP".to_string(),
                description: "Search files with a regex pattern. Long result sets are truncated \
                    to a match cap; narrow the pattern, or ask for a different window with limit."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "pattern": { "type": "string", "description": "Regex pattern." },
                        "path": { "type": "string", "description": "Optional path to search in." },
                        "limit": {
                            "type": "integer",
                            "description": "Maximum number of matches to return."
                        },
                        "before": {
                            "type": "integer",
                            "description": "Context lines to return before each match (0-50).",
                            "minimum": 0,
                            "maximum": 50
                        },
                        "after": {
                            "type": "integer",
                            "description": "Context lines to return after each match (0-50).",
                            "minimum": 0,
                            "maximum": 50
                        }
                    },
                    "required": ["pattern"]
                }),
            },
        },
    ]
}

/// The WRITE/STR_REPLACE/DELETE tool schemas a coder-role subagent binds explicitly via its
/// def's `tools:` list (see `SubagentTool`). Kept out of [`discovery_tool_definitions`] on
/// purpose: only the stateful session — which filters by bound tools — ever sees these, so a
/// loop advertising the discovery set unfiltered stays read-only.
pub fn mutation_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "WRITE".to_string(),
                description: "Write the full contents of a file, creating it if missing and \
                    overwriting it otherwise."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to write." },
                        "contents": { "type": "string", "description": "Full file contents." }
                    },
                    "required": ["path", "contents"]
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "STR_REPLACE".to_string(),
                description: "Replace one unique occurrence of a string in a file. Fails when \
                    the string is missing or matches more than once."
                    .to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to edit." },
                        "old_string": {
                            "type": "string",
                            "description": "Exact text to replace (must be unique in the file)."
                        },
                        "new_string": { "type": "string", "description": "Replacement text." }
                    },
                    "required": ["path", "old_string", "new_string"]
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "DELETE".to_string(),
                description: "Delete a file.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "File path to delete." }
                    },
                    "required": ["path"]
                }),
            },
        },
    ]
}

/// The remaining exec-catalog tools a def may bind: `SHELL` (a mutating tool, gated exactly like
/// the three above) plus `AWAIT`/`READ_LINTS`/`SEMANTIC_SEARCH`, which the host tool engine
/// provides. Like [`mutation_tool_definitions`], only the stateful session — which filters by
/// bound tools — ever sees these, so a loop advertising the discovery set unfiltered stays
/// read-only.
pub fn engine_tool_definitions() -> Vec<ToolDefinition> {
    vec![
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "SHELL".to_string(),
                description: "Run a shell command in the workspace.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "command": { "type": "string", "description": "Command line to run." },
                        "block_until_ms": {
                            "type": "integer",
                            "description": "Milliseconds to wait before backgrounding the job."
                        }
                    },
                    "required": ["command"]
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "AWAIT".to_string(),
                description: "Wait for a background shell job to complete.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "job_id": { "type": "string", "description": "Job to wait for." },
                        "task_id": { "type": "string", "description": "Task to wait for." },
                        "timeout_ms": {
                            "type": "integer",
                            "description": "Give up after this many milliseconds."
                        },
                        "block_until_ms": {
                            "type": "integer",
                            "description": "Milliseconds to block before returning progress."
                        }
                    }
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "READ_LINTS".to_string(),
                description: "Read linting diagnostics for the workspace.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "path": { "type": "string", "description": "Optional path to scope to." }
                    }
                }),
            },
        },
        ToolDefinition {
            tool_type: "function".to_string(),
            function: ToolFunctionDef {
                name: "SEMANTIC_SEARCH".to_string(),
                description: "Search the codebase semantically.".to_string(),
                parameters: serde_json::json!({
                    "type": "object",
                    "properties": {
                        "query": { "type": "string", "description": "Natural-language query." },
                        "path": { "type": "string", "description": "Optional path to scope to." }
                    },
                    "required": ["query"]
                }),
            },
        },
    ]
}

/// Request body for `/v1/chat/completions`.
#[derive(Debug, Serialize)]
pub struct ChatCompletionRequest {
    pub model: String,
    pub messages: Vec<ChatMessage>,
    pub tools: Vec<ToolDefinition>,
    pub tool_choice: serde_json::Value,
    pub temperature: f32,
    /// The greatest number of tokens the provider may generate for this turn, or `None` to let
    /// it generate until it stops of its own accord.
    ///
    /// Omitted from the body entirely when `None`, so a caller that sets no bound sends exactly
    /// the request it always did. A turn the provider cut at this bound comes back with
    /// `finish_reason: "length"`, which is the only way a caller can tell a truncated answer from
    /// a finished one.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub max_tokens: Option<u32>,
}

/// Response from `/v1/chat/completions`.
#[derive(Debug, Deserialize)]
pub struct ChatCompletionResponse {
    pub choices: Vec<ChatChoice>,
    /// Token accounting for the call. Absent when the endpoint omits `usage`; a partial `usage`
    /// object counts missing counters as zero rather than failing the response parse.
    #[serde(default, deserialize_with = "deserialize_usage")]
    pub usage: Option<TokenUsage>,
}

/// Map the wire `usage {prompt_tokens, completion_tokens}` onto [`TokenUsage`], tolerating an
/// absent object (`None`) or missing individual counters (zero).
fn deserialize_usage<'de, D>(deserializer: D) -> Result<Option<TokenUsage>, D::Error>
where
    D: serde::Deserializer<'de>,
{
    #[derive(Deserialize)]
    struct RawUsage {
        #[serde(default)]
        prompt_tokens: u64,
        #[serde(default)]
        completion_tokens: u64,
    }
    let raw: Option<RawUsage> = Option::deserialize(deserializer)?;
    Ok(raw.map(|r| TokenUsage {
        input_tokens: r.prompt_tokens,
        output_tokens: r.completion_tokens,
    }))
}

#[derive(Debug, Deserialize)]
pub struct ChatChoice {
    pub message: ChatMessage,
    pub finish_reason: Option<String>,
}

/// The chat-completions call a provider loop runs: one `/v1/chat/completions` request in, the
/// model's answer out. A caller holds this port instead of this crate's HTTP client, so its edge
/// to the implementation is the interface alone — `OpenAiClient` is one implementation of it,
/// which the composition root builds through [`ChatCompletionsFactory`].
#[async_trait::async_trait]
pub trait ChatCompletions: Send + Sync {
    /// Send a chat completion request and return the response. A transport failure, a non-2xx
    /// answer or an unparseable body is an error carrying what the endpoint said.
    async fn complete(
        &self,
        request: ChatCompletionRequest,
    ) -> Result<ChatCompletionResponse, Box<dyn std::error::Error + Send + Sync>>;
}

/// Builds the [`ChatCompletions`] a caller reaches one provider through. The caller owns the
/// endpoint, the credential and the transport budget — it resolves them per call — and asks this
/// factory for the client that carries them.
#[async_trait::async_trait]
pub trait ChatCompletionsFactory: Send + Sync {
    /// A client for the OpenAI-compatible endpoint at `base_url`, authenticating with `api_key`
    /// when one is set (a local endpoint needs none), under the transport budget
    /// `connect_timeout`/`request_timeout`.
    fn for_base_url(
        &self,
        base_url: &str,
        api_key: Option<String>,
        connect_timeout: std::time::Duration,
        request_timeout: std::time::Duration,
    ) -> std::sync::Arc<dyn ChatCompletions>;
}
