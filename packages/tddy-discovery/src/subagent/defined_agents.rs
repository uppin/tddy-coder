//! The [`DefinedAgents`] of one process: the registry, behind one provider queue.

use crate::api::agent_def::SpecializedAgentDef;
use crate::api::subagent::{
    DefinedAgentConversation, DefinedAgents, SubagentError, SubagentSession,
};
use crate::provider_queue::ProviderQueue;
use crate::subagent::{SubagentConfig, SubagentRegistry};

/// Opens defined agents' conversations in this process, queued at one gate.
///
/// One queue for the whole process, because the contention is: a process holds one of these, and the
/// agents it opens are precisely the ones that end up pointed at the same local endpoint. Session
/// 01a0e200 was two of them on one Ollama; with one queue between them the second turn waits here,
/// counted and bounded, instead of inside the provider's socket for 38 minutes.
///
/// Sharing it costs nothing where there is nothing to share: the queue is keyed by endpoint, so
/// conversations on different providers never meet in it.
#[derive(Default)]
pub struct QueuedDefinedAgents {
    queue: ProviderQueue,
}

impl DefinedAgents for QueuedDefinedAgents {
    fn open(
        &self,
        def: SpecializedAgentDef,
        conversation: DefinedAgentConversation,
    ) -> Result<Box<dyn SubagentSession>, SubagentError> {
        let DefinedAgentConversation {
            access,
            system_prompt,
            worktree_reset,
            worktree_sync,
        } = conversation;
        let mut config = SubagentConfig::new(access).with_provider_queue(self.queue.clone());
        if let Some(prompt) = system_prompt {
            config = config.with_system_prompt(prompt);
        }
        if let Some(port) = worktree_reset {
            config = config.with_worktree_reset(port);
        }
        if let Some(port) = worktree_sync {
            config = config.with_worktree_sync(port);
        }
        let name = def.name.clone();
        SubagentRegistry::from_defs(vec![def]).create(&name, config)
    }
}
