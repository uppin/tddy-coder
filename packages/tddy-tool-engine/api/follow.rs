//! The page a follow tool answers, and the encoding of its `cursor` and `limit`.

use serde::{Deserialize, Serialize};
use tddy_changeset_format::agent_activity::SequencedActivity;
use tddy_changeset_format::pending_question::PendingQuestion;

/// The page size a call without a `limit` gets.
pub const FOLLOW_PAGE_DEFAULT: usize = 50;
/// The most items one page holds.
pub const FOLLOW_PAGE_MAX: usize = 200;

/// One page of a follow tool's answer.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct FollowPage<T> {
    pub items: Vec<T>,
    /// Pass back as `cursor` to continue; for activity, also what to poll from later.
    pub next_cursor: String,
    pub has_more: bool,
    /// Set when the `limit` asked for was above [`FOLLOW_PAGE_MAX`].
    #[serde(skip_serializing_if = "Option::is_none")]
    pub clamped_to: Option<usize>,
}

/// The page size `limit` asks for, and the maximum it was clamped to when it asked for more.
pub fn page_size(limit: Option<usize>) -> (usize, Option<usize>) {
    match limit {
        None | Some(0) => (FOLLOW_PAGE_DEFAULT, None),
        Some(n) if n > FOLLOW_PAGE_MAX => (FOLLOW_PAGE_MAX, Some(FOLLOW_PAGE_MAX)),
        Some(n) => (n, None),
    }
}

/// `cursor` as a position, or `None` for the start (empty). A cursor that is not a decimal position
/// is refused: it is not something a page ever returned.
pub fn parse_cursor(cursor: &str) -> Result<Option<u64>, String> {
    let cursor = cursor.trim();
    if cursor.is_empty() {
        return Ok(None);
    }
    cursor.parse::<u64>().map(Some).map_err(|_| {
        format!("invalid cursor {cursor:?}: pass back the next_cursor a page returned, or leave it empty")
    })
}

/// One transcript entry as `ReadSessionTranscript` returns it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct TranscriptItem {
    /// The frame's position from the oldest; what the cursor counts in.
    pub seq: u64,
    /// `agent_message`, `user_message`, `agent_thought`, `tool_call` (its text is the call's title),
    /// `plan` or `other`.
    pub kind: String,
    pub text: String,
    /// Set on a tool call; ask with it for the call's whole input and output.
    pub tool_call_id: String,
    pub truncated: bool,
}

/// What the daemon reads for `ReadSessionActivity`: every call of the session, the question
/// it waits on, and the name it was given.
#[derive(Debug, Clone, Default, PartialEq)]
pub struct SessionActivity {
    /// Every call, coalesced by `call_id`, with its place in the log — not the capped tail.
    pub records: Vec<SequencedActivity>,
    pub pending_question: Option<PendingQuestion>,
    /// The name the session was given (`RenameSession`), or `None` for an unnamed session.
    pub display_name: Option<String>,
}

/// One tool call's whole input and output (`GetAcpToolCallDetail`'s answer).
#[derive(Debug, Clone, Default, PartialEq, Eq)]
pub struct ToolCallBodies {
    pub raw_input: Option<String>,
    pub raw_output: Option<String>,
}
