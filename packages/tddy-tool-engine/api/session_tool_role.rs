//! What a session's role entitles its agent to.

/// What a session's role entitles its agent to among the project-home tools.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionToolRole {
    /// The project-home session: every project-home tool, and nothing else that writes.
    ProjectHome,
    /// A session that can spawn conversations (grill-me): the daemon-wide catalog, the four start
    /// tools (`#start-parity` 9/9) and the two answer tools (`#home-inbox` 6/8, 8/9), for its own
    /// project alone.
    ConversationSpawner,
    /// Any other session: the daemon-wide catalog.
    Ordinary,
}
