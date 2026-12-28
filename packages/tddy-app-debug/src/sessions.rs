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
    /// The session's display name, as its `.session.yaml` records it — or the session id when it
    /// carries none, so a prompt naming the session is never blank (`#app-debug` n3: the eval
    /// approval prompt shows it).
    pub name: String,
}

/// The sessions of this daemon.
pub trait SessionSource: Send + Sync {
    /// `session_id` of `os_user`, or `None` when that user has no such session.
    fn session(&self, os_user: &str, session_id: &str) -> Option<SessionFacts>;
}

/// The production source: `.session.yaml` under each OS user's sessions base.
pub struct SessionsDirSource {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    tddy_data_dir: Option<PathBuf>,
    /// The per-user path layout (`#flat-ports` p10): the kernel's real resolver, built and
    /// injected by the wiring crate.
    user_dirs: std::sync::Arc<dyn tddy_daemon_kernel_api::api::UserDirs>,
}

impl SessionsDirSource {
    #[must_use]
    pub fn new(
        fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
        tddy_data_dir: Option<PathBuf>,
        user_dirs: std::sync::Arc<dyn tddy_daemon_kernel_api::api::UserDirs>,
    ) -> Self {
        Self {
            fs,
            tddy_data_dir,
            user_dirs,
        }
    }
}

impl SessionSource for SessionsDirSource {
    fn session(&self, os_user: &str, session_id: &str) -> Option<SessionFacts> {
        let base = self
            .user_dirs
            .sessions_base_for_user(os_user, self.tddy_data_dir.as_deref())?;
        let session_dir =
            tddy_changeset_api::api::session_lifecycle::unified_session_dir_path(&base, session_id);
        let metadata = match tddy_changeset_api::api::session_metadata::read_session_metadata_on(
            &*self.fs,
            &session_dir,
        ) {
            Ok(metadata) => metadata,
            Err(e) => {
                log::debug!(
                    "app debug tools: session {session_id} of {os_user} has no readable \
                     .session.yaml: {e}"
                );
                return None;
            }
        };
        Some(SessionFacts {
            session_id: session_id.to_string(),
            project_id: metadata.project_id,
            os_user: os_user.to_string(),
            orchestrator: tddy_changeset_api::api::session_metadata::is_orchestrator_role(
                metadata.session_role.as_deref().unwrap_or_default(),
            ),
            name: metadata
                .display_name
                .unwrap_or_else(|| session_id.to_string()),
        })
    }
}
