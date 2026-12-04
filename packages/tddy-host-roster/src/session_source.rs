//! Automatic entries from the sessions dir: the session's own `.session.yaml` (its agent daemon,
//! codebase daemon, SSH / Coder target), every session whose `changeset.yaml` names it as
//! `orchestrator_session_id`, and its `work-queue.yaml` items (`session_id`, `linked_sessions`).
//!
//! A session's daemon is not persisted (`SessionEntry.daemon_instance_id` is stamped at read
//! time): a session found in this daemon's sessions dir runs on `local_daemon_instance_id` unless
//! its metadata names an agent daemon or a target. A linked session on another daemon contributes
//! that daemon only — its metadata is not readable here.

use std::path::Path;

use async_trait::async_trait;

use crate::model::{AutoHost, RosterError};
use crate::ports::RosterSessionSource;

/// [`RosterSessionSource`] over a sessions dir on this daemon.
pub struct SessionDirRosterSource {
    local_daemon_instance_id: String,
}

impl SessionDirRosterSource {
    pub fn new(local_daemon_instance_id: impl Into<String>) -> Self {
        Self {
            local_daemon_instance_id: local_daemon_instance_id.into(),
        }
    }
}

#[async_trait]
impl RosterSessionSource for SessionDirRosterSource {
    async fn auto_hosts(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError> {
        let _ = (sessions_base, session_id, &self.local_daemon_instance_id);
        todo!("TODO(host-roster): implement")
    }
}
