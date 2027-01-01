//! An open conversation with a coding agent, and what opens one.

use std::sync::Arc;

use tddy_agent_backend_api::api::acp::{HeadlessCommand, OpenSession};
use tddy_agent_backend_api::api::conversation_drivers::AcpOpenError;
use tddy_discovery_api::api::subagent::SubagentSession;

use super::approvals::PermissionParking;
use super::launcher::LaunchedAgent;

/// A conversation's usage binding and the context it resolves against — the same evaluation the
/// session's usage stream runs for the conversation, so the totals agree with its row.
#[derive(Debug, Clone)]
pub struct UsageReading {
    /// The agent's `usage:` binding.
    pub section: tddy_usage_api::api::UsageSection,
    /// The paths the binding's templates resolve against; `conversation_id` names this
    /// conversation.
    pub ctx: tddy_usage_api::api::UsageContext,
    /// What evaluates the binding over the agent's files.
    pub usage: Arc<dyn tddy_usage_api::api::UsageAccounting>,
}

/// An open conversation with a coding agent.
pub trait CodingAgentConversation: SubagentSession {
    /// What approvals for this conversation park on.
    fn permission_parking(&self) -> Arc<dyn PermissionParking>;

    /// Report this conversation's totals from `reading` — what its agent's binding finds in the
    /// files the conversation writes.
    fn report_usage_from(&mut self, reading: UsageReading);
}

/// What an ACP conversation is opened with, once its agent is launched.
pub struct AcpConversationOpening {
    pub agent: LaunchedAgent,
    pub session: OpenSession,
    pub model: String,
}

/// Opens a coding agent's conversation.
#[async_trait::async_trait]
pub trait CodingAgentSessions: Send + Sync {
    /// A conversation whose every turn runs `command`; nothing is started until a turn is.
    fn headless(&self, command: HeadlessCommand, model: String)
        -> Box<dyn CodingAgentConversation>;

    /// Open the session of the ACP agent `opening` names.
    async fn open_acp(
        &self,
        opening: AcpConversationOpening,
    ) -> Result<Box<dyn CodingAgentConversation>, AcpOpenError>;
}
