//! What a session's process asks of its daemon, as a port.

use async_trait::async_trait;

use crate::api::{ConversationWorktreeOp, FacilitatingDaemon, SessionExecToolAnswer};

/// A conversation's worktree, as its daemon answers for it. Each answer is the daemon's JSON, or an
/// error in the same shape.
#[async_trait]
pub trait ConversationWorktrees: Send + Sync {
    /// Apply `op` to the conversation's worktree.
    async fn conversation_worktree(
        &self,
        conversation_id: &str,
        op: ConversationWorktreeOp,
    ) -> String;

    /// Merge the session worktree's current files into the conversation's worktree.
    async fn sync_conversation_worktree(&self, conversation_id: &str) -> String;

    /// Reset the conversation's worktree to `commit`, or to its base when `commit` is `None`.
    async fn reset_conversation_worktree(
        &self,
        conversation_id: &str,
        commit: Option<&str>,
    ) -> String;

    /// The diff `from..to` of the conversation (either bound `None`: base / tip).
    async fn diff_conversation_worktree(
        &self,
        conversation_id: &str,
        from: Option<&str>,
        to: Option<&str>,
    ) -> String;

    /// Apply the conversation's commits `from..=to` that are not in `already_pulled` to the session
    /// worktree.
    async fn pull_conversation_range(
        &self,
        conversation_id: &str,
        from: Option<&str>,
        to: Option<&str>,
        already_pulled: &[String],
    ) -> String;
}

/// What a session's process asks its daemon for: tool calls, approvals, and the exec tools it may
/// be offered. The program installs the implementation.
#[async_trait]
pub trait SessionToolClient: FacilitatingDaemon + ConversationWorktrees {
    /// Run a tool call in the session's daemon.
    async fn dispatch_session_tool(&self, tool_name: &str, args: serde_json::Value) -> String;

    /// Run a tool call for a conversation, in the worktree that conversation owns.
    async fn dispatch_conversation_tool(
        &self,
        conversation_id: &str,
        tool_name: &str,
        args: serde_json::Value,
    ) -> String;

    /// Which exec tools this session may use.
    async fn session_exec_tool_answer(&self) -> SessionExecToolAnswer;

    /// Ask the daemon to decide a permission prompt raised by a conversation. `Ok(true)` is an
    /// allow; an `Err` carries why there is no answer, and is never an allow.
    async fn request_approval(
        &self,
        conversation_id: &str,
        tool_name: &str,
        input: &serde_json::Value,
    ) -> Result<bool, String>;
}
