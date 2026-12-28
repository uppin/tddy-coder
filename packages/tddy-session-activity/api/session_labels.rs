//! A session's display label, as every surface on this host names it.

/// A session's display label, as every surface on this host names it.
///
/// A port rather than a rule a caller applies, because the label falls back to the workflow goal
/// out of `session_list_enrichment` — the module that serves `ListSessions`, which stays in the
/// implementation's host. Re-deriving it from a different source would name sessions correctly
/// right up until the two disagreed, and the whole point of the shared rule is that the chat, the
/// drawer and a notification cannot disagree.
pub trait SessionLabels: Send + Sync {
    /// The label `session_id` is shown under, read from `sessions_base`. Never fails: a label is
    /// display text, and a session directory that cannot be read still has a short id.
    fn label_for(&self, sessions_base: &std::path::Path, session_id: &str) -> String;
}
