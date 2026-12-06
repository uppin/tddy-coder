//! What a grant needs to know about a session when the operator switches it on: which project it
//! belongs to, and whether it is an ordinary session (orchestrator and project-home sessions get no
//! switch). Read **once, at grant time**, from the operator's own action — the gate later reads the
//! project from the grant, never from the session's `.session.yaml`, which the session can write.

use std::path::PathBuf;

/// A session as a grant records it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFacts {
    pub session_id: String,
    pub project_id: String,
    /// The OS user whose sessions directory holds the session.
    pub os_user: String,
    /// True for an orchestrator or project-home session.
    pub orchestrator: bool,
}

/// The sessions of this daemon.
pub trait SessionSource: Send + Sync {
    /// `session_id` of `os_user`, or `None` when that user has no such session.
    fn session(&self, os_user: &str, session_id: &str) -> Option<SessionFacts>;
}

/// The production source: `.session.yaml` under each OS user's sessions base.
pub struct SessionsDirSource {
    tddy_data_dir: Option<PathBuf>,
}

impl SessionsDirSource {
    #[must_use]
    pub fn new(tddy_data_dir: Option<PathBuf>) -> Self {
        Self { tddy_data_dir }
    }
}

impl SessionSource for SessionsDirSource {
    fn session(&self, os_user: &str, session_id: &str) -> Option<SessionFacts> {
        let _ = (&self.tddy_data_dir, os_user, session_id);
        // TODO(windows): implement
        unimplemented!("TODO(windows): implement SessionsDirSource::session")
    }
}
