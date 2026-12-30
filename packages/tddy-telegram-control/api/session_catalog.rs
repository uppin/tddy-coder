//! The session operations the control plane drives, as ports in its own interface.
//!
//! Listing, enriching, deleting and branch ownership used to name
//! `tddy-session-activity`'s reader, enrichment and deletion modules (and, through the
//! `tddy-session-lifecycle` facade, the worktree service's branch rule). They are ports here
//! instead: `tddy-daemon`'s wiring implements them over those modules and injects the
//! implementation where it builds the harness, and a test injects a double. What crosses the
//! boundary is only what a chat surface reads — a listed session's id, creation stamp, status
//! and liveness, and the two display strings a list row is enriched with.

use std::path::Path;

/// One session of a listing, reduced to what the list, the chain parent picker and the
/// branch-owner scan read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSession {
    pub session_id: String,
    /// Creation stamp as the session record carries it; listings sort on it verbatim.
    pub created_at: String,
    pub status: String,
    /// Whether the daemon holds a live agent for the session.
    pub is_active: bool,
}

/// The display strings one listed session is enriched with.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ListedSessionStatus {
    pub workflow_state: String,
    pub elapsed_display: String,
}

/// The session that owns a branch, reduced to the id the chat switches to.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct BranchOwner {
    pub session_id: String,
}

/// The session operations the control plane drives: listing and enriching the sessions under
/// a base, deleting one, and finding which session owns a branch.
///
/// Implemented by `tddy-daemon`'s wiring over the session reader, the list enrichment, the
/// deletion path and the branch-ownership rule; the control plane names no implementation.
/// `live` is the daemon's live session ids, read from its held processes by the caller.
pub trait SessionCatalog: Send + Sync {
    /// Every session recorded under `sessions_base`, in any order.
    fn list_sessions(
        &self,
        sessions_base: &Path,
        live: &[String],
    ) -> anyhow::Result<Vec<ListedSession>>;

    /// The enriched display of the session at `session_dir`.
    fn session_status(&self, session_dir: &Path) -> anyhow::Result<ListedSessionStatus>;

    /// Delete `session_id`'s directory under `sessions_base`, with its worktree. The caller
    /// closes the session's room and stops its processes first, in that order.
    fn delete_session(&self, sessions_base: &Path, session_id: &str) -> anyhow::Result<()>;

    /// The session under `sessions_base` that owns `branch`, or `None` when no session
    /// claims it. An active claimant beats a dormant one; between equals the most recently
    /// updated wins.
    fn session_owning_branch(
        &self,
        sessions_base: &Path,
        branch: &str,
        live: &[String],
    ) -> anyhow::Result<Option<BranchOwner>>;
}

/// A catalog that knows no sessions: every listing is empty, enrichment and deletion are
/// refused, and no branch has an owner. What a harness built without the daemon's session
/// machinery — every test fixture that does not inject one — is given, so the call still
/// happens on one code path rather than on a branch.
pub struct NoSessionCatalog;

impl SessionCatalog for NoSessionCatalog {
    fn list_sessions(
        &self,
        _sessions_base: &Path,
        _live: &[String],
    ) -> anyhow::Result<Vec<ListedSession>> {
        Ok(Vec::new())
    }

    fn session_status(&self, _session_dir: &Path) -> anyhow::Result<ListedSessionStatus> {
        anyhow::bail!("session catalog not configured")
    }

    fn delete_session(&self, _sessions_base: &Path, _session_id: &str) -> anyhow::Result<()> {
        anyhow::bail!("session catalog not configured")
    }

    fn session_owning_branch(
        &self,
        _sessions_base: &Path,
        _branch: &str,
        _live: &[String],
    ) -> anyhow::Result<Option<BranchOwner>> {
        Ok(None)
    }
}
