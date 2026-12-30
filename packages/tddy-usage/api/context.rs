//! What a binding is resolved against.

use std::path::PathBuf;

/// What a binding's templates resolve against for one session, and what labels its main row.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct UsageContext {
    /// `{agent_home}` — the agent's HOME as a host path. `None` when the session has none.
    pub agent_home: Option<PathBuf>,
    /// `{session_dir}` — the session's directory; also where `egress/accounting.json` lives.
    pub session_dir: PathBuf,
    /// `{conversation_id}` — the main conversation's id.
    pub conversation_id: Option<String>,
    /// `{worktree}` — the session's working tree.
    pub worktree: Option<PathBuf>,
    /// The `agent` of the main conversation's row — the spec's id, passed as data.
    pub agent_label: String,
    /// The model a main row reports when its files name none.
    pub fallback_model: String,
}
