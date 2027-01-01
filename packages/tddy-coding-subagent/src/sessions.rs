use std::sync::Arc;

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
