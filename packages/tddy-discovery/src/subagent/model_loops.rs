//! The [`ModelLoops`] a program installs: each conversation a [`SpecializedSubagentSession`].

use super::{SpecializedSubagentSession, SubagentSession};
use crate::api::subagent::{ModelLoop, ModelLoops};

/// Each conversation a [`SpecializedSubagentSession`] of its own.
pub struct SpecializedModelLoops;

impl ModelLoops for SpecializedModelLoops {
    fn open(&self, conversation: ModelLoop) -> Box<dyn SubagentSession> {
        let session = SpecializedSubagentSession::new(
            conversation.base_url,
            conversation.model,
            conversation.api_key,
            conversation.max_turns,
            conversation.access,
            conversation.system_prompt,
            conversation.tools,
        );
        match conversation.worktree_sync {
            Some(port) => Box::new(session.syncing_worktree_through(port)),
            None => Box::new(session),
        }
    }
}
