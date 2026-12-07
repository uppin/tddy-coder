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
        self.grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .insert(grant.session_id.clone(), grant);
    }

    /// Revoke `session_id`'s grant, returning it.
    pub fn revoke(&self, session_id: &str) -> Option<Grant> {
        self.grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .remove(session_id)
    }

    /// `session_id`'s grant, if the operator switched it on since the daemon started.
    #[must_use]
    pub fn get(&self, session_id: &str) -> Option<Grant> {
        self.grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .get(session_id)
            .cloned()
    }

    /// Every grant, ordered by session id.
    #[must_use]
    pub fn list(&self) -> Vec<Grant> {
        let mut grants: Vec<Grant> = self
            .grants
            .lock()
            .unwrap_or_else(std::sync::PoisonError::into_inner)
            .values()
            .cloned()
            .collect();
        grants.sort_by(|a, b| a.session_id.cmp(&b.session_id));
        grants
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn a_grant_of(session_id: &str, project_id: &str) -> Grant {
        Grant {
            session_id: session_id.to_string(),
            project_id: project_id.to_string(),
            granted_by: "operator".to_string(),
            granted_at_unix_ms: 1,
        }
    }

    #[test]
    fn a_grant_is_read_back_and_listed_until_it_is_revoked() {
        // Given a grant for one session
        let store = GrantStore::new();
        store.grant(a_grant_of("s-1", "p"));

        // When it is read, listed, then revoked
        let read = store.get("s-1");
        let listed = store.list();
        let revoked = store.revoke("s-1");

        // Then it was there until revoked, and is gone after
        assert_eq!(read, Some(a_grant_of("s-1", "p")));
        assert_eq!(listed, vec![a_grant_of("s-1", "p")]);
        assert_eq!(revoked, Some(a_grant_of("s-1", "p")));
        assert_eq!((store.get("s-1"), store.list()), (None, vec![]));
    }

    #[test]
    fn granting_a_session_again_replaces_its_earlier_grant() {
        // Given a session granted twice, the second time on another project
        let store = GrantStore::new();
        store.grant(a_grant_of("s-1", "first"));
        store.grant(a_grant_of("s-1", "second"));

        // When the grants are listed
        // Then only the latest one is held
        assert_eq!(store.list(), vec![a_grant_of("s-1", "second")]);
    }

    #[test]
    fn grants_are_listed_by_session_id_and_an_unknown_revoke_is_nothing() {
        // Given grants made out of order
        let store = GrantStore::new();
        store.grant(a_grant_of("s-b", "p"));
        store.grant(a_grant_of("s-a", "p"));

        // When listed, and when an unknown session is revoked
        let listed: Vec<String> = store.list().into_iter().map(|g| g.session_id).collect();

        // Then they are ordered by session id, and the unknown revoke returns nothing
        assert_eq!(listed, vec!["s-a".to_string(), "s-b".to_string()]);
        assert_eq!(store.revoke("s-unknown"), None);
    }
}
