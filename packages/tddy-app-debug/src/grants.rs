//! The operator's per-session switches. Held **in memory only** (decision D8): nothing is written to
//! disk, so a daemon restart revokes every grant, and no file exists for same-uid code to forge.

use std::collections::HashMap;
use std::sync::Mutex;

/// One session the operator switched on.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Grant {
    pub session_id: String,
    /// The project the session belonged to at grant time, as the daemon saw it — the gate reads the
    /// project from here, never from the session's own `.session.yaml`.
    pub project_id: String,
    pub granted_by: String,
    pub granted_at_unix_ms: i64,
}

/// The grants of one running daemon.
#[derive(Default)]
pub struct GrantStore {
    grants: Mutex<HashMap<String, Grant>>,
}

impl GrantStore {
    /// An empty store: what every daemon start begins with.
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// Record `grant`, replacing any earlier grant of the same session.
    pub fn grant(&self, grant: Grant) {
        let _ = (&self.grants, grant);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement GrantStore::grant")
    }

    /// Revoke `session_id`'s grant, returning it.
    pub fn revoke(&self, session_id: &str) -> Option<Grant> {
        let _ = session_id;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement GrantStore::revoke")
    }

    /// `session_id`'s grant, if the operator switched it on since the daemon started.
    #[must_use]
    pub fn get(&self, session_id: &str) -> Option<Grant> {
        let _ = session_id;
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement GrantStore::get")
    }

    /// Every grant, ordered by session id.
    #[must_use]
    pub fn list(&self) -> Vec<Grant> {
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement GrantStore::list")
    }
}
