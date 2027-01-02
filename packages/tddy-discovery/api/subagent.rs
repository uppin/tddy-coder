//! The subagent vocabulary: stateful sessions exposed over MCP by `tddy-tools` (see
//! docs/ft/coder/managed-codebase-subagents.md). Unlike a one-shot invoke, a [`SubagentSession`]
//! is a long-lived conversation: `prompt()` can be called repeatedly and each call sees the prior
//! turns.
//!
//! [`CodebaseAccess`] lets the internal READ/GLOB/GREP tool loop read either the local filesystem
//! (`Local`) or a proxied codebase through an injected dispatch function (`Managed`) — the same
//! function `tddy-tools` uses for its exec-tool proxying — without any caller of this interface
//! depending on `tddy-tools`/`tddy-rpc`/`tddy-stdio`.
//!
//! The turn loops, the codebase scanning and the registry that builds a session are the
//! implementation's, re-exported at the old paths.

pub mod defined_agents;
pub mod grep_context;
pub mod model_loop;
pub mod permission;
pub mod replacement;
pub mod result_summary;
pub mod tool_arguments;
pub mod transcript;
pub mod turn_request;
pub mod worktree_reset;
pub mod worktree_sync;
pub mod yield_condition;

pub use defined_agents::{DefinedAgentConversation, DefinedAgents};
pub use grep_context::{ContextLine, GrepContext, GREP_CONTEXT_LINE_CEILING};
pub use model_loop::{ModelLoop, ModelLoops};
pub use permission::{
    answer_delivered_while_held, answered_output, permission_title, permission_tool_call_id,
    request_input_json, AnsweredBy, PermissionAnswer, PermissionAnswering, PermissionChoice,
    PermissionRequestView, PermissionToolCall, MAIN_AGENT_NAME,
};
pub use replacement::{validate_replacement, Replacement, REPLACEMENT_RESULT_LIMIT};
pub use result_summary::{summarize, ResultSummary, SUMMARY_FIRST_LINE_CHARS};
pub use tddy_subagent_worktree_api::api::change_facts::{FileCounts, LineCounts, WorktreeChange};
pub use tool_arguments::{validate_tool_arguments, ArgumentProblem, ArgumentViolation};
pub use transcript::{
    preview_of, MessageDescriptor, MessageId, MessageRole, ToolCallDescriptor,
    MESSAGE_PREVIEW_CHARS,
};
pub use turn_request::{TurnRequest, SUBAGENT_MAX_TURNS_CEILING, SUBAGENT_MIN_TURNS};
pub use worktree_reset::{ResetTarget, WorktreeReset, WorktreeResetPort};
pub use worktree_sync::{
    sync_notice, sync_refusal, RewindApplied, SyncAnswer, WorktreeSync, WorktreeSyncPort,
    SYNC_NOTICE_PATHS,
};
pub use yield_condition::{
    evaluate as evaluate_yield_condition, validate as validate_yield_conditions, OutcomeFact, When,
    YieldCondition, YIELD_CONDITION_LIMIT, YIELD_CONTAINS_LIMIT,
};

use std::future::Future;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;

/// A single block of subagent response content — currently text-only, mirroring ACP's
/// `ContentBlock`.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
pub struct ContentBlock {
    #[serde(rename = "type")]
    pub block_type: String,
    pub text: String,
}

impl ContentBlock {
    pub fn text(text: impl Into<String>) -> Self {
        Self {
            block_type: "text".to_string(),
            text: text.into(),
        }
    }
}

/// Mirrors ACP's `PromptResponse.stopReason`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StopReason {
    EndTurn,
    MaxTurnRequests,
    Cancelled,
    /// The model refused the turn because its context window is full.
    ///
    /// A stop reason rather than an error, for the same reason [`Self::MaxTurnRequests`] is one:
    /// the caller should get the work that was gathered instead of a failure string. It is not a
    /// condition this conversation can recover from — its history is still oversized, so every
    /// further prompt re-sends it — so the outcome carries a handoff brief for a fresh one.
    ContextExhausted,
    /// The provider stopped generating because the turn hit the max-output-token bound.
    ///
    /// Mirrors ACP's `max_tokens`. `finish_reason` was parsed and only logged until this existed,
    /// so a model cut off mid-sentence produced an outcome shaped exactly like a finished one —
    /// a truncated answer a caller had no way to tell from a whole one. What the model did
    /// produce still comes back: a cut answer is still work, and discarding it would make the
    /// caller re-run the turn to recover what it already said.
    MaxTokens,
    /// The caller's condition on a tool call fired, and the turn stopped at that call — the
    /// result already appended stays in the transcript, and the model is never sent it.
    ///
    /// A stop reason rather than an error for the same reason [`Self::MaxTurnRequests`] is one:
    /// the caller asked to be handed control at exactly this point, so the work up to and
    /// including the yielded call is the answer. The outcome names the fired condition and the
    /// yielded tool message's id, which is the id a resume-with-replacement consumes.
    YieldedToCaller,
    /// A coding agent asked permission for a tool call, and the turn yielded the request to the
    /// caller. The agent's own turn is still running, paused on the question: the caller answers
    /// with a resume carrying a [`PermissionAnswer`], which continues that turn. The outcome's
    /// [`PromptOutcome::permission_request`] names the request.
    PermissionRequested,
}

/// Result of one [`SubagentSession::take_turn`] call — the loop's yield point.
#[derive(Debug, Clone)]
pub struct PromptOutcome {
    pub stop_reason: StopReason,
    pub content: Vec<ContentBlock>,
    /// Tokens spent by this call — the sum across every model turn it ran.
    pub usage: crate::api::openai::TokenUsage,
    /// The messages **this turn appended**, in the order they happened — not the whole history.
    ///
    /// What a caller reads to see what the agent actually did, and the only way it can learn an id
    /// to rewind to. A turn that is a `{stopReason, content, usage}` and nothing else cannot say
    /// that its 54 tool calls were all refused, which is how incident 2026-09-26 ran to two
    /// fabricated summaries with two readers watching.
    pub messages: Vec<MessageDescriptor>,
    /// The budget actually applied, when the caller asked for more than
    /// [`SUBAGENT_MAX_TURNS_CEILING`] and was given the ceiling instead; `None` when the caller got
    /// what it asked for.
    pub clamped_max_turns: Option<u32>,
    /// The condition that fired, when the turn stopped on [`StopReason::YieldedToCaller`] —
    /// which condition, as the caller wrote it. `None` for every other stop reason.
    pub fired_condition: Option<yield_condition::YieldCondition>,
    /// The tool message's id the turn stopped at, when it stopped on
    /// [`StopReason::YieldedToCaller`] — the id a resume-with-replacement names. `None` for
    /// every other stop reason.
    pub yielded_message_id: Option<MessageId>,
    /// What a rewind did to the conversation's worktree — where it now stands and which commits it
    /// dropped. `None` when the turn rewound nothing, the caller kept the worktree
    /// (`resetWorktree: false`), or the conversation has no worktree.
    pub worktree_reset: Option<WorktreeReset>,
    /// What the turn's sync merged from the caller before it ran — `None` when nothing was merged
    /// (no worktree, an unchanged caller, or `syncWorktree: false`).
    pub worktree_sync: Option<WorktreeSync>,
    /// The request the turn yielded on, when it stopped on [`StopReason::PermissionRequested`];
    /// `None` for every other stop reason.
    pub permission_request: Option<PermissionRequestView>,
}

impl PromptOutcome {
    /// An outcome with no per-turn transcript and no clamp to report — the shape of every
    /// construction site that is not a subagent turn loop.
    pub fn new(
        stop_reason: StopReason,
        content: Vec<ContentBlock>,
        usage: crate::api::openai::TokenUsage,
    ) -> Self {
        Self {
            stop_reason,
            content,
            usage,
            messages: Vec::new(),
            clamped_max_turns: None,
            fired_condition: None,
            yielded_message_id: None,
            worktree_reset: None,
            worktree_sync: None,
            permission_request: None,
        }
    }
}

/// Error from a subagent session or the codebase-access layer it uses internally.
#[derive(Debug)]
pub struct SubagentError(pub String);

impl std::fmt::Display for SubagentError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

impl std::error::Error for SubagentError {}

impl SubagentError {
    /// A request option that acts on an OpenAI-loop transcript, sent to a coding agent — which
    /// keeps its own history and exposes none of it to rewind, correct or condition on.
    pub fn unsupported_by_coding_agent(option: &str) -> Self {
        SubagentError(format!(
            "`{option}` is not supported by a coding agent: it acts on a model-loop transcript, and a \
             coding agent keeps its own"
        ))
    }
}

/// Refuse a system-prompt override that is present but says nothing.
///
/// The caller meant to send something, and an empty prefix reads in the transcript as a deliberate
/// silence. It matters beyond that on the wire: `OpenAgentConversationRequest.system_prompt` is a
/// proto3 string, where "absent" and "empty" are the same bytes — so a blank override handed to a
/// remotely-run agent would arrive as *no* override and the conversation would quietly run under
/// the def's prompt instead.
///
/// One function rather than a check at each site, because there are three: the registry that
/// builds a local turn loop, the client that sends an open to the facilitating daemon, and the
/// daemon that serves it. Three spellings of this rule would be three answers to the same call.
pub fn refuse_blank_system_prompt(prompt: Option<&str>) -> Result<(), SubagentError> {
    match prompt.is_some_and(|prompt| prompt.trim().is_empty()) {
        true => Err(SubagentError(
            "the system prompt override is blank: a conversation is opened with the agent's own system prompt when none is given, so send the prompt you meant or omit it"
                .to_string(),
        )),
        false => Ok(()),
    }
}

impl From<String> for SubagentError {
    fn from(message: String) -> Self {
        SubagentError(message)
    }
}

impl From<&str> for SubagentError {
    fn from(message: &str) -> Self {
        SubagentError(message.to_string())
    }
}

/// A live, stateful conversation with a subagent. One instance per conversation id.
#[async_trait]
pub trait SubagentSession: Send {
    /// Take one turn on this conversation: ask something new, carry on from where it stopped, or
    /// rewind to a named message and try again — see [`TurnRequest`].
    async fn take_turn(&mut self, request: TurnRequest) -> Result<PromptOutcome, SubagentError>;

    /// Ask this conversation a new question under the agent definition's own turn budget — the
    /// plain case, and the one nearly every caller wants.
    async fn prompt(&mut self, text: &str) -> Result<PromptOutcome, SubagentError>;

    /// The model this conversation talks to (e.g. an Ollama tag or a hosted model id).
    fn model(&self) -> &str;

    /// Running token total across every `prompt()` call made on this session.
    fn cumulative_usage(&self) -> crate::api::openai::TokenUsage;

    /// What this conversation's history currently costs to send — the most recent turn's prompt
    /// tokens.
    ///
    /// Occupancy, not spend. [`Self::cumulative_usage`]'s input figure is the sum of every turn's
    /// prompt, and every turn re-sends the whole history, so it is a sum of growing prefixes that
    /// over-counts the window several times over: a caller watching it cannot tell a nearly-full
    /// conversation from one that has merely run many cheap turns.
    fn context_tokens(&self) -> u64;

    /// The last `max_messages` messages of the history, oldest first, each truncated to a bound.
    ///
    /// Verbatim where the handoff brief is lossy: sometimes the useful thing is exactly where the
    /// agent was standing when it stopped. Answers for a conversation that has already exhausted
    /// its context — such a conversation is unpromptable, but it is not unreadable, and it stays in
    /// the open table until it is cancelled.
    ///
    /// Bounded per message so that reading the tail of one full context cannot fill the reader's
    /// own.
    fn tail(&self, max_messages: usize) -> Vec<String>;

    /// The updates this conversation streams as its turns run, or `None` when it does not stream: a
    /// model loop answers each turn whole, when the turn ends.
    ///
    /// The receiver carries only what is sent after it is created, so a caller takes it before the
    /// first turn runs. Every call returns a receiver of the same stream.
    fn updates(
        &self,
    ) -> Option<tokio::sync::broadcast::Receiver<tddy_agent_backend_api::api::acp_update::AcpUpdate>>
    {
        None
    }

    /// The handle a permission request this conversation parks is answered through, or `None` when
    /// the conversation parks none. The daemon's `AnswerAgentPermission` reaches a conversation's
    /// parked requests through it, without holding the conversation's own lock.
    fn permission_answerer(&self) -> Option<std::sync::Arc<dyn PermissionAnswering>> {
        None
    }

    /// The handle this conversation's running turn is cancelled through while the conversation stays
    /// open, or `None` when a turn cannot be cancelled on its own (a model loop: its cancel closes the
    /// conversation). Read once when the conversation opens and held beside it, because a running
    /// turn holds the conversation's own lock.
    fn turn_canceller(&self) -> Option<std::sync::Arc<dyn TurnCancelling>> {
        None
    }
}

/// Cancels a conversation's running turn and keeps the conversation: a coding agent's ACP
/// `session/cancel`. A request the turn is parked on is answered as cancelled first.
#[async_trait]
pub trait TurnCancelling: Send + Sync {
    /// Cancel the running turn, if any, and return once it has ended (or the cancel's own bound has
    /// passed). With no turn running there is nothing to cancel, and that is not an error.
    async fn cancel_turn(&self) -> Result<(), SubagentError>;
}

/// Boxed async dispatch fn injected by the caller (`tddy-tools`) for managed codebase access.
/// Takes the capitalized tool name (`"Read"`/`"Glob"`/`"Grep"`) and its JSON args, and returns the
/// raw result JSON as a string (mirroring `session_tool_client::dispatch_session_tool`'s shape).
pub type ManagedDispatchFn = Arc<
    dyn Fn(String, serde_json::Value) -> Pin<Box<dyn Future<Output = String> + Send>> + Send + Sync,
>;

/// How a subagent's internal READ/GLOB/GREP tool calls reach the codebase.
pub enum CodebaseAccess {
    /// Direct host filesystem access (a co-located subagent), through the filesystem port.
    Local(std::sync::Arc<dyn tddy_fs_contract::Fs>),
    /// Proxied through an injected dispatch function, keeping any caller of this interface free of
    /// a dependency on `tddy-tools`/`tddy-rpc`/`tddy-stdio`.
    Managed(ManagedDispatchFn),
}

impl CodebaseAccess {
    /// Direct host filesystem access through the disk port — the composition root's
    /// spelling of the `Local` case.
    pub fn local(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self::Local(fs)
    }

    /// Build a [`CodebaseAccess::Managed`] from an async dispatch closure.
    pub fn managed<F>(dispatch: F) -> Self
    where
        F: Fn(String, serde_json::Value) -> Pin<Box<dyn Future<Output = String> + Send>>
            + Send
            + Sync
            + 'static,
    {
        CodebaseAccess::Managed(Arc::new(dispatch))
    }

    /// Parse a dispatch fn's raw result string, surfacing `is_error: true` responses as `Err`
    /// rather than returning the error envelope as if it were a successful result.
    pub fn parse_dispatch_result(result: &str) -> Result<serde_json::Value, SubagentError> {
        let value: serde_json::Value = serde_json::from_str(result)
            .map_err(|e| SubagentError(format!("invalid dispatch response JSON: {e}")))?;
        if value
            .get("is_error")
            .and_then(|v| v.as_bool())
            .unwrap_or(false)
        {
            let message = value
                .get("error")
                .and_then(|v| v.as_str())
                .unwrap_or("managed dispatch error");
            return Err(SubagentError(message.to_string()));
        }
        Ok(value)
    }
}

/// Default number of paths a single un-windowed GLOB returns before truncating.
///
/// 200 because a path is about the size of a line of source, so 200 of them cost a few thousand
/// tokens — affordable in the 32k window a fast local agent runs in, and enough to see the shape
/// of a directory. Session 01a0e200's `GLOB **/*` returned 408,282 bytes of tree into exactly
/// such a window.
///
/// Unlike `READ`, this one is still applied when the model names no `limit`: `GLOB` has no
/// `offset`, so a truncated match set cannot be paged and the cap is the only bound there is.
/// See `docs/dev/todo/2026-09-27-glob-and-grep-cannot-be-paged.md`.
pub const DEFAULT_GLOB_PATH_CAP: usize = 200;

/// Default number of matches a single un-windowed GREP returns before truncating.
///
/// Half [`DEFAULT_GLOB_PATH_CAP`] because a match is not a path: each one carries the matching
/// line's whole text alongside the file and line number, so it costs several times what a path
/// does, and 100 of them is the same order of context as 200 paths. The `GREP` that ran in
/// session 01a0e200's fatal turn returned 180,475 bytes.
pub const DEFAULT_GREP_MATCH_CAP: usize = 100;

/// Canonical exec-tool names a subagent can declare as replaced (mirrors
/// `tddy_sandbox::workspace_exec_tool_names()`; kept local to avoid a cross-crate dependency for a
/// name list).
const CANONICAL_EXEC_TOOL_NAMES: &[&str] = &[
    "Read",
    "Write",
    "StrReplace",
    "Delete",
    "Grep",
    "Glob",
    "Shell",
    "Await",
    "ReadLints",
    "SemanticSearch",
];

/// Normalize a list of free-form tool-name tokens against the canonical exec-tool catalog: trim,
/// case-insensitive match, canonical casing, drop unrecognized tokens (never fabricate a tool
/// name), de-duplicate preserving first-occurrence order.
pub fn normalize_replaced_tools(tools: &[String]) -> Vec<String> {
    let mut out: Vec<String> = Vec::new();
    for token in tools {
        let token = token.trim();
        if token.is_empty() {
            continue;
        }
        if let Some(canonical) = CANONICAL_EXEC_TOOL_NAMES
            .iter()
            .find(|canonical| canonical.eq_ignore_ascii_case(token))
        {
            let canonical = canonical.to_string();
            if !out.contains(&canonical) {
                out.push(canonical);
            }
        }
    }
    out
}

/// Deduped, canonical union of every def's own `replaces` list. Pure aggregation: a def's own
/// `replaces` is the only source of a withdrawn tool — no name is special-cased and no override
/// widens the set (see docs/ft/daemon/session-agent-roster.md § Tool replacement, without
/// behaviour).
pub fn resolve_replaced_tools_for_defs(
    defs: &[crate::api::agent_def::SpecializedAgentDef],
) -> Vec<String> {
    let combined: Vec<String> = defs.iter().flat_map(|def| def.replaces.clone()).collect();
    normalize_replaced_tools(&combined)
}
