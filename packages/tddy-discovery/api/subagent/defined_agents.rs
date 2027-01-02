//! Opening conversations with agents whose turn loop runs in the caller's process, as a port.

use std::sync::Arc;

use crate::api::agent_def::SpecializedAgentDef;
use crate::api::subagent::{
    CodebaseAccess, SubagentError, SubagentSession, WorktreeResetPort, WorktreeSyncPort,
};

/// What the caller of a defined agent's conversation supplies, that the definition cannot.
pub struct DefinedAgentConversation {
    pub access: CodebaseAccess,
    /// Replaces the definition's own prompt for this conversation.
    pub system_prompt: Option<String>,
    pub worktree_reset: Option<Arc<dyn WorktreeResetPort>>,
    pub worktree_sync: Option<Arc<dyn WorktreeSyncPort>>,
}

/// Opens conversations with agents whose turn loop runs in this process.
pub trait DefinedAgents: Send + Sync {
    fn open(
        &self,
        def: SpecializedAgentDef,
        conversation: DefinedAgentConversation,
    ) -> Result<Box<dyn SubagentSession>, SubagentError>;
}
