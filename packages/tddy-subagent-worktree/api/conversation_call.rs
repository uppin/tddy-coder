//! The per-call conversation rule, in two phases: which root a conversation's tool call runs at,
//! and what follows a mutating one.

use std::future::Future;
use std::path::{Path, PathBuf};
use std::pin::Pin;

/// A boxed future, so [`ConversationCalls`] stays usable as a trait object.
pub type BoxFuture<'a, T> = Pin<Box<dyn Future<Output = T> + Send + 'a>>;

/// A call whose root is ready: the tool runs at [`Self::root`].
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PreparedCall {
    pub conversation_id: String,
    pub tool_name: String,
    pub root: PathBuf,
    /// Whether what the call changes is committed once it has run.
    pub commits: bool,
}

/// Why a conversation's call cannot run. It never runs in the session worktree instead.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum ConversationCallRefused {
    /// The id cannot be a conversation; the message says why.
    UnsafeId(String),
    /// The conversation's worktree could not be prepared.
    WorktreeNotPrepared {
        conversation: String,
        reason: String,
    },
}

/// Applies the conversation rule around one tool call:
///
/// - a **read-only** call runs in the conversation's worktree if it has one, else in the session
///   worktree — a conversation that only reads never creates one;
/// - a **mutating** call creates the worktree if needed, runs in it, and is committed with the
///   tool's name as the subject.
pub trait ConversationCalls: Send + Sync {
    /// Pick the root of `tool_name`'s call, creating the worktree for a mutating one.
    fn prepare<'a>(
        &'a self,
        session_worktree: &'a Path,
        session_id: &'a str,
        conversation_id: &'a str,
        tool_name: &'a str,
    ) -> BoxFuture<'a, Result<PreparedCall, ConversationCallRefused>>;

    /// Commit `call`, which has run, and return `result_json` with what it changed on it —
    /// untouched for a call that commits nothing.
    fn finish<'a>(
        &'a self,
        session_worktree: &'a Path,
        session_id: &'a str,
        call: PreparedCall,
        result_json: &'a str,
    ) -> BoxFuture<'a, String>;
}
