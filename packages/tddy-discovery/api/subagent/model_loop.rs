//! The port a host opens a model agent's conversation through, so that the host names no turn
//! loop.

use std::sync::Arc;

use super::{CodebaseAccess, SubagentSession, WorktreeSyncPort};
use crate::api::agent_def::SubagentTool;

/// What one conversation with a model agent is opened with.
///
/// No `Debug`: `api_key` is a credential.
pub struct ModelLoop {
    pub base_url: String,
    pub model: String,
    pub api_key: Option<String>,
    pub max_turns: u32,
    pub access: CodebaseAccess,
    pub system_prompt: Option<String>,
    pub tools: Vec<SubagentTool>,
    /// Where a turn asks for the caller's files before it runs; `None` syncs nothing.
    pub worktree_sync: Option<Arc<dyn WorktreeSyncPort>>,
}

/// Opens the turn loop that runs a model agent's conversation.
pub trait ModelLoops: Send + Sync {
    fn open(&self, conversation: ModelLoop) -> Box<dyn SubagentSession>;
}
