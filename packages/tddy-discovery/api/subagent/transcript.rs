//! The addressable history of one subagent conversation: every message it holds carries an id, so
//! a caller can be told what a turn did and can name a point to send the conversation back to.
//!
//! What lives here is the value half a turn outcome reports: the descriptor types a caller reads.
//! The conversation's own stateful history is the implementation's (`Transcript`), which mints the
//! ids and re-exports these at the old paths.

use crate::api::openai::ChatMessage;

/// How much of one message a [`MessageDescriptor`] carries.
///
/// A descriptor is a handle for choosing a rewind point, not a copy of the payload: one `Read`
/// result in incident 2026-09-26 was 42 KB, and a turn outcome enumerating a handful of those
/// would cost its reader more context than the turn itself did.
pub const MESSAGE_PREVIEW_CHARS: usize = 240;

/// A message's identity for the life of its conversation.
///
/// The spelling is deliberately opaque — callers compare, store and hand ids back, and nothing
/// about how one is built is part of the contract. Two properties are: an id names exactly one
/// message, and an id a rewind discarded is never minted again.
#[derive(
    Debug, Clone, PartialEq, Eq, Hash, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
pub struct MessageId(String);

impl MessageId {
    pub fn as_str(&self) -> &str {
        &self.0
    }

    /// The id of a conversation's `ordinal`-th message. Every conversation mints its ids this one
    /// way, so an id handed back to any of them reads the same.
    #[must_use]
    pub fn from_ordinal(ordinal: u64) -> Self {
        MessageId(format!("m{ordinal}"))
    }
}

impl From<&str> for MessageId {
    fn from(id: &str) -> Self {
        MessageId(id.to_string())
    }
}

impl From<String> for MessageId {
    fn from(id: String) -> Self {
        MessageId(id)
    }
}

impl std::fmt::Display for MessageId {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(f, "{}", self.0)
    }
}

/// Who a history message is from, as the chat protocol spells it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum MessageRole {
    /// The def's seed prompt. Present in the history and therefore addressable, but never part of
    /// a turn's appended messages — it is written once, at construction, before any turn runs.
    System,
    User,
    Assistant,
    Tool,
}

impl MessageRole {
    /// The role of a chat message, or `None` for a spelling this build does not model.
    ///
    /// `None` rather than a default: a message whose role is not one of these four is a message
    /// this code cannot describe, and describing it as a user turn would misreport who said it.
    pub fn of(message: &ChatMessage) -> Option<Self> {
        match message.role.as_str() {
            "system" => Some(MessageRole::System),
            "user" => Some(MessageRole::User),
            "assistant" => Some(MessageRole::Assistant),
            "tool" => Some(MessageRole::Tool),
            _ => None,
        }
    }
}

/// One tool call an assistant message made: which tool, and what it asked for.
///
/// The arguments are the half that was missing. In session 01a0e200 a main agent reading a
/// subagent's turn could see that three `READ`s had failed but not that all three asked for the
/// same path with a stray quote on the end — the one reader positioned to notice the subagent was
/// emitting broken arguments was handed a tool name and an error string, and could only conclude
/// "wrong file, try another".
///
/// Bounded for the reason [`MessageDescriptor::preview`] is: a `WRITE` carries a whole file in its
/// arguments, and an outcome enumerating several of those would cost its reader more context than
/// the turn it describes.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ToolCallDescriptor {
    pub name: String,
    /// The call's arguments as the model wrote them, cut to [`MESSAGE_PREVIEW_CHARS`].
    pub arguments: String,
}

/// What one message in a conversation was, in the form a caller reads to decide what to do next.
///
/// `camelCase` on the wire, because this is serialized **inside** the MCP turn outcome, whose
/// other fields are `stopReason`, `inputTokens`, `outputTokens`, `totalTokens` and
/// `clampedMaxTurns`. Without the rename an agent reads `isError` in the tool description and
/// `is_error` in the payload, which is a small lie of exactly the kind this surface exists to stop
/// telling.
#[derive(Debug, Clone, PartialEq, serde::Serialize, serde::Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct MessageDescriptor {
    pub id: MessageId,
    pub role: MessageRole,
    /// The tool that produced a `tool`-role message, by name.
    pub tool: Option<String>,
    /// The tool calls an `assistant`-role message made, in the order it made them — each by name
    /// and by what it asked for.
    pub tool_calls: Vec<ToolCallDescriptor>,
    /// Whether this message reports a tool call that produced no result.
    ///
    /// The field whose absence let incident 2026-09-26 run for 54 refused calls: a main agent
    /// reading a subagent's turn could see how many messages went by, but not that every one of
    /// them was a refusal.
    pub is_error: bool,
    /// The message's own text, cut to [`MESSAGE_PREVIEW_CHARS`].
    pub preview: String,
    /// The structured facts of a `tool`-role message's result — `None` for every other role and
    /// for a dispatch that produced nothing (whose shape [`ResultSummary::Error`] names and
    /// whose text the `preview` already carries).
    ///
    /// Serialized as an externally tagged object — `{"read": {…}}` — so a caller dispatches on
    /// the same tool name it dispatches the tool call on. Absent rather than `null` when there
    /// is nothing to say, matching the descriptor's other optional readings.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub result_summary: Option<super::result_summary::ResultSummary>,
    /// What a mutating tool call did to the conversation's own worktree — files created, updated
    /// and removed, lines added and removed, and the commit that recorded it. `None` for a read,
    /// for every non-`tool` role, and for a call whose codebase has no conversation worktree.
    ///
    /// A sibling of `result_summary` rather than a field inside it: it describes the worktree, not
    /// the tool's answer, and `SHELL` / `AWAIT` change files their own summaries never mention.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub worktree_change: Option<tddy_subagent_worktree_api::api::change_facts::WorktreeChange>,
}

/// Cut `text` to [`MESSAGE_PREVIEW_CHARS`], marking that it was cut.
///
/// Counted in `char`s, not bytes: a byte slice through a multi-byte character panics.
pub fn preview_of(text: &str) -> String {
    let total = text.chars().count();
    if total <= MESSAGE_PREVIEW_CHARS {
        return text.to_string();
    }
    let kept: String = text.chars().take(MESSAGE_PREVIEW_CHARS - 1).collect();
    format!("{kept}…")
}
