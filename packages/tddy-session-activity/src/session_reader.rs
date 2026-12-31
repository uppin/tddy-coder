//! Read session metadata from user's `~/.tddy/sessions/<session_id>/`.

use std::path::Path;

use tddy_changeset_api::api::session_metadata::{
    read_session_metadata_on, SessionMetadata, SESSION_METADATA_FILENAME,
};
use tddy_changeset_format::agent_run_record::{agent_run_on, AgentRun};
use tddy_changeset_format::session_metadata::reads_host_paths;
use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_session_store_api::api::output::SESSIONS_SUBDIR;

/// How live a listed session is (`#live-truth` 3/5,
/// docs/ft/daemon/1-WIP/PRD-2026-12-07-liveness-states.md).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SessionLiveness {
    /// The daemon holds its agent.
    Live,
    /// A detach watcher holds it but cannot ask its location: its agent may run.
    Unreachable,
    /// Nothing holds it, and its run is recorded running.
    WasLive,
    /// Its run is recorded ended, or it records none.
    Stopped,
}

/// Session entry for listing (from .session.yaml).
#[derive(Debug, Clone)]
pub struct SessionEntry {
    pub session_id: String,
    pub created_at: String,
    pub status: String,
    pub repo_path: String,
    pub project_id: String,
    pub pid: Option<u32>,
    /// True exactly when [`Self::liveness`] is [`SessionLiveness::Live`].
    pub is_active: bool,
    pub liveness: SessionLiveness,
    pub tool: String,
    pub session_type: String,
    pub updated_at: String,
    pub livekit_room: String,
    pub previous_session_id: String,
    /// Daemon holding this session's worktree when it is not this one — a split session
    /// (docs/ft/daemon/remote-managed-worktree.md). Empty for co-located sessions. Persisted rather
    /// than stamped at read time, because a split session has two hosts and neither can be recovered
    /// from which daemon answered the listing.
    pub codebase_daemon_instance_id: String,
    /// The paired `workspace` session on that daemon. Empty for co-located sessions.
    pub codebase_session_id: String,
    /// OpenSSH `Host` alias this session's exec catalog runs on. Empty = local tools.
    pub ssh_config_host: String,
    /// Where this session's agent runs when that is not this daemon's host (`.session.yaml`'s
    /// `target`); `None` for a session whose agent runs here.
    pub target: Option<tddy_changeset_api::api::session_target::SessionTarget>,
    /// Whether the session was started in managed-codebase mode (`.session.yaml`).
    pub managed_codebase: bool,
    /// Whether the session's main agent runs in a jail (`.session.yaml`'s `sandbox: true`).
    pub sandbox: bool,
    /// The session's standing role (`.session.yaml`); empty for an ordinary session.
    pub session_role: String,
    /// Whether the session's agent reads this host's filesystem directly
    /// ([`reads_host_paths`]).
    pub reads_host_paths: bool,
    /// The mark an orchestrator put on this session, from `.session.yaml`.
    pub orchestration_mark: Option<tddy_changeset_api::api::orchestration_mark::OrchestrationMark>,
    /// The name the session was given (`.session.yaml`'s `display_name`); empty when it has none.
    pub display_name: String,
}

// The process-table probes live in the crate's interface (`api::process_probe`); re-exported here
// at the reader's old path, so a liveness ask keeps its spelling.
pub use tddy_session_activity_api::api::process_probe::{
    is_pid_alive, is_pid_alive_from_kill_result,
};

/// List sessions under `{sessions_base}/sessions/`.
/// Each subdir with `.session.yaml` is returned.
/// `is_active` is true when `live` holds the session: the recorded pid is never consulted.
pub fn list_sessions_in_dir_on(
    fs: &dyn tddy_fs_contract::Fs,
    sessions_base: &Path,
    live: &LiveSessions,
) -> anyhow::Result<Vec<SessionEntry>> {
    let mut result = Vec::new();
    let sessions_root = sessions_base.join(SESSIONS_SUBDIR);
    let entries = match fs.read_dir(&sessions_root) {
        Ok(e) => e,
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => return Ok(vec![]),
        Err(e) => return Err(e.into()),
    };

    for path in entries {
        // `metadata_follow`, as before: `is_dir` follows a link.
        if !matches!(fs.metadata_follow(&path), Ok(m) if m.kind == tddy_fs_contract::FsKind::Dir) {
            continue;
        }
        let session_dir = path;
        let metadata_path = session_dir.join(SESSION_METADATA_FILENAME);
        if !fs.exists(&metadata_path) {
            continue;
        }
        let metadata: SessionMetadata = match read_session_metadata_on(fs, &session_dir) {
            Ok(m) => m,
            Err(_) => continue,
        };
        let is_active = live.contains(&metadata.session_id);
        let liveness = liveness_of(fs, &session_dir, &metadata.session_id, live);
        let reads_host_paths = reads_host_paths(&metadata);
        result.push(SessionEntry {
            session_id: metadata.session_id,
            created_at: metadata.created_at,
            status: metadata.status,
            repo_path: metadata.repo_path.unwrap_or_default(),
            project_id: metadata.project_id,
            pid: metadata.pid,
            is_active,
            liveness,
            tool: metadata.tool.unwrap_or_default(),
            session_type: metadata.session_type.unwrap_or_default(),
            updated_at: metadata.updated_at,
            livekit_room: metadata.livekit_room.unwrap_or_default(),
            previous_session_id: metadata.previous_session_id.unwrap_or_default(),
            codebase_daemon_instance_id: metadata.codebase_daemon_instance_id.unwrap_or_default(),
            codebase_session_id: metadata.codebase_session_id.unwrap_or_default(),
            ssh_config_host: metadata.ssh_config_host.unwrap_or_default(),
            target: metadata.target,
            managed_codebase: metadata.managed_codebase,
            sandbox: metadata.sandbox == Some(true),
            session_role: metadata.session_role.unwrap_or_default(),
            reads_host_paths,
            orchestration_mark: metadata.orchestration_mark,
            display_name: metadata.display_name.unwrap_or_default(),
        });
    }

    Ok(result)
}

/// How live `session_id` is, from what this daemon holds (`live`) and what its directory records of
/// its agent's run (`#live-truth` 1/5's `agent-run`).
pub fn liveness_of(
    fs: &dyn tddy_fs_contract::Fs,
    session_dir: &Path,
    session_id: &str,
    live: &LiveSessions,
) -> SessionLiveness {
    if live.contains(session_id) {
        return SessionLiveness::Live;
    }
    if live.is_unreachable(session_id) {
        return SessionLiveness::Unreachable;
    }
    match agent_run_on(fs, session_dir) {
        Some(AgentRun::Running { .. }) => SessionLiveness::WasLive,
        Some(AgentRun::Ended { .. }) | None => SessionLiveness::Stopped,
    }
}

/// This daemon's own answer to `tddy-worktree-service`'s question about sessions.
///
/// The branch-ownership rule lives with worktrees; what claims a branch is a session, which is this
/// crate's. Implementing the port here rather than moving the reader is what keeps that boundary a
/// boundary — see [`tddy_worktree_service_rules::branch_owner`].
pub struct DaemonSessionListing {
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    live: LiveSessions,
}

impl DaemonSessionListing {
    /// A listing that reads sessions' activity off `live`, this daemon's live set.
    pub fn new(fs: std::sync::Arc<dyn tddy_fs_contract::Fs>, live: LiveSessions) -> Self {
        Self { fs, live }
    }
}

impl tddy_worktree_service_rules::branch_owner::SessionListing for DaemonSessionListing {
    fn recorded_branch(
        &self,
        sessions_base: &std::path::Path,
        session_id: &str,
    ) -> Option<String> {
        let session_dir = sessions_base.join(SESSIONS_SUBDIR).join(session_id);
        tddy_changeset_api::api::store::read_changeset_on(&*self.fs, &session_dir)
            .ok()
            .and_then(|changeset| changeset.branch)
    }

    fn sessions_under(
        &self,
        sessions_base: &std::path::Path,
    ) -> anyhow::Result<Vec<tddy_worktree_service_rules::branch_owner::SessionClaim>> {
        Ok(
            list_sessions_in_dir_on(&*self.fs, sessions_base, &self.live)?
                .into_iter()
                .map(|s| {
                    // A session held while its location cannot be asked claims its branch as an
                    // active owner would: its agent may still run there (`#live-truth` 3/5).
                    let possibly_running = self.live.may_be_running(&s.session_id);
                    tddy_worktree_service_rules::branch_owner::SessionClaim {
                        session_id: s.session_id,
                        is_active: possibly_running,
                        status: s.status,
                        updated_at: s.updated_at,
                    }
                })
                .collect(),
        )
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::fs;
    use tddy_changeset_api::api::session_metadata::{
        write_session_metadata_on, InitialToolSessionMetadataOpts, SessionMetadata,
    };
    use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
    use tddy_session_store_api::api::output::SESSIONS_SUBDIR;
    // The probe under test, through the interface it moved into (`api::process_probe`).
    use tddy_session_activity_api::api::process_probe::is_pid_alive_from_kill_result;

    /// Records `session_id` under `sessions_base`, with `pid` as its recorded pid.
    fn a_recorded_session(sessions_base: &std::path::Path, session_id: &str, pid: Option<u32>) {
        let dir = sessions_base.join(SESSIONS_SUBDIR).join(session_id);
        fs::create_dir_all(&dir).unwrap();
        let metadata = SessionMetadata::initial_tool(
            session_id.to_string(),
            InitialToolSessionMetadataOpts {
                project_id: "proj-1".to_string(),
                pid,
                ..InitialToolSessionMetadataOpts::default()
            },
        );
        write_session_metadata_on(&tddy_fs_testing::DiskFs, &dir, &metadata).unwrap();
    }

    fn is_active_in(entries: &[SessionEntry], session_id: &str) -> bool {
        entries
            .iter()
            .find(|e| e.session_id == session_id)
            .expect("the session is listed")
            .is_active
    }

    #[test]
    fn a_session_whose_recorded_pid_is_a_running_process_but_not_live_lists_inactive() {
        // Given a session recording this very process's pid — alive by definition
        let temp = tempfile::tempdir().unwrap();
        a_recorded_session(temp.path(), "recycled-pid", Some(std::process::id()));

        // When
        let entries =
            list_sessions_in_dir_on(&tddy_fs_testing::DiskFs, temp.path(), &LiveSessions::none())
                .unwrap();

        // Then
        assert!(!is_active_in(&entries, "recycled-pid"));
    }

    #[test]
    fn a_live_session_lists_active_without_a_recorded_pid() {
        // Given
        let temp = tempfile::tempdir().unwrap();
        a_recorded_session(temp.path(), "live-session", None);

        // When
        let entries = list_sessions_in_dir_on(
            &tddy_fs_testing::DiskFs,
            temp.path(),
            &LiveSessions::of(["live-session"]),
        )
        .unwrap();

        // Then
        assert!(is_active_in(&entries, "live-session"));
    }

    #[test]
    fn list_sessions_returns_new_metadata_fields() {
        let temp = tempfile::tempdir().unwrap();
        let session_id = "test-reader-session-001";
        let session_dir = temp.path().join(SESSIONS_SUBDIR).join(session_id);
        fs::create_dir_all(&session_dir).unwrap();

        let metadata = SessionMetadata {
            owner_subject: None,
            display_name: None,
            effort: None,
            session_id: session_id.to_string(),
            project_id: "".to_string(),
            created_at: "2026-06-21T10:00:00Z".to_string(),
            updated_at: "2026-06-21T11:00:00Z".to_string(),
            status: "active".to_string(),
            repo_path: Some("/tmp/my-repo".to_string()),
            pid: None,
            tool: Some("tddy-coder".to_string()),
            livekit_room: Some("room-abc".to_string()),
            pending_elicitation: false,
            previous_session_id: Some("prev-session-000".to_string()),
            session_type: Some("tool".to_string()),
            model: None,
            cursor_chat_id: None,
            harness_resume_token: None,
            activity_status: None,
            hook_token: None,
            sandbox: None,
            agent: None,
            recipe: None,
            agents: Vec::new(),
            agents_rev: 0,
            legacy_specialized_agents: Vec::new(),
            codebase_daemon_instance_id: None,
            codebase_session_id: None,
            agent_daemon_instance_id: None,
            agent_session_id: None,
            ssh_config_host: None,
            target: None,
            managed_codebase: false,
            session_role: None,
            tmux_session: None,
            orchestration_mark: None,
            agent_conversations: Vec::new(),
        };
        write_session_metadata_on(&tddy_fs_testing::DiskFs, &session_dir, &metadata).unwrap();

        let entries =
            list_sessions_in_dir_on(&tddy_fs_testing::DiskFs, temp.path(), &LiveSessions::none())
                .unwrap();
        assert_eq!(entries.len(), 1);
        assert_eq!(entries[0].tool, "tddy-coder");
        assert_eq!(entries[0].livekit_room, "room-abc");
        assert_eq!(entries[0].updated_at, "2026-06-21T11:00:00Z");
        assert_eq!(entries[0].session_type, "tool");
        assert_eq!(entries[0].previous_session_id, "prev-session-000");
        assert_eq!(entries[0].ssh_config_host, "");
    }

    #[test]
    #[cfg(unix)]
    fn is_pid_alive_treats_eperm_as_alive_and_esrch_as_dead() {
        // Given kernel return values from `kill(pid, 0)`:
        // - 0: process exists and caller may signal it
        // - -1 with EPERM: process exists and belongs to another OS user (supervised cross-user)
        // - -1 with ESRCH: no such process
        assert!(is_pid_alive_from_kill_result(0, None));
        assert!(is_pid_alive_from_kill_result(-1, Some(libc::EPERM)));
        assert!(!is_pid_alive_from_kill_result(-1, Some(libc::ESRCH)));
    }
}
