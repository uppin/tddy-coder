//! The port usage is evaluated through.

use std::path::Path;

use super::{ConversationRecord, UsageContext, UsageSection};

/// Evaluates agents' usage bindings over the files the agents write.
pub trait UsageAccounting: std::fmt::Debug + Send + Sync {
    /// Every conversation `section` yields for the session `ctx` describes, the main one first.
    fn account(&self, section: &UsageSection, ctx: &UsageContext) -> Vec<ConversationRecord>;

    /// The session's usage snapshot from the context its launch recorded, `binding_for` giving the
    /// binding of a spec id. A session with no context reports only its tddy subagents.
    fn session_usage(
        &self,
        session_dir: &Path,
        binding_for: &dyn Fn(&str) -> Option<UsageSection>,
    ) -> Vec<ConversationRecord>;
}
