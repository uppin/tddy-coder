//! What a split session's codebase host is watched for.

/// One split session whose codebase lives on another daemon.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct CodebaseHostSubscription {
    pub session_id: String,
    pub os_user: String,
    pub project_id: String,
    /// The session's repo label (the drawer's label for it).
    pub label: String,
    /// The codebase host's daemon instance id.
    pub codebase_host: String,
}
