//! A session host's records: the sessions a sessions directory holds, how a listed row is
//! enriched, how a session's record is deleted, and the answer wait its launch records.

use std::path::Path;
use std::time::Duration;

use tddy_changeset_api::api::orchestration_mark::OrchestrationMark;
use tddy_changeset_api::api::session_target::SessionTarget;
use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_git_exec_contract::GitProgram;
use tddy_projects_api::api::ProjectStore;
use tddy_rpc::Status;
use tddy_service_interface::proto::session::SessionEntry as ProtoSessionEntry;
use tddy_session_files_api::api::context_docs::SessionContextDocs;
use tddy_worktree_service_api::api::host_worktrees::HostWorktrees;
use tddy_worktree_service_rules::branch_owner;

use crate::api::session_labels::SessionLabels;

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
    pub target: Option<SessionTarget>,
    /// Whether the session was started in managed-codebase mode (`.session.yaml`).
    pub managed_codebase: bool,
    /// Whether the session's main agent runs in a jail (`.session.yaml`'s `sandbox: true`).
    pub sandbox: bool,
    /// The session's standing role (`.session.yaml`); empty for an ordinary session.
    pub session_role: String,
    /// Whether the session's agent reads this host's filesystem directly.
    pub reads_host_paths: bool,
    /// The mark an orchestrator put on this session, from `.session.yaml`.
    pub orchestration_mark: Option<OrchestrationMark>,
    /// The name the session was given (`.session.yaml`'s `display_name`); empty when it has none.
    pub display_name: String,
}

/// The sessions a sessions directory holds.
pub trait SessionCatalog: Send + Sync {
    /// Every session recorded under `sessions_base`, `is_active` when `live` holds it.
    fn sessions_in(
        &self,
        sessions_base: &Path,
        live: &LiveSessions,
    ) -> anyhow::Result<Vec<SessionEntry>>;

    /// The sessions as the branch-owner rule reads them, over `live`.
    fn branch_claims(&self, live: LiveSessions) -> Box<dyn branch_owner::SessionListing>;

    /// Copy what the session in `session_dir` records beyond its `.session.yaml` into its row.
    fn enrich_row(
        &self,
        context_docs: &dyn SessionContextDocs,
        session_dir: &Path,
        entry: &mut ProtoSessionEntry,
    ) -> anyhow::Result<()>;

    /// The work queue the session in `session_dir` owns, as a row's `work_queue_json`; empty when
    /// it owns none.
    fn work_queue_json(&self, session_dir: &Path) -> String;
}

/// The deletion of a session's record, and what decides whether its worktree goes with it.
pub trait SessionDeletion: Send + Sync {
    /// Whether a session of `session_type` owns the worktree it records.
    fn worktree_removal_applies_to(&self, session_type: &str) -> bool;

    /// Whether the session in `session_dir` records `worktree` as the one cut for it.
    fn records_its_own_worktree(&self, session_dir: &Path, worktree: &Path) -> bool;

    /// Delete the session's directory, and its own worktree when it has one.
    fn delete_session_directory(
        &self,
        git: &GitProgram,
        sessions_base: &Path,
        session_id: &str,
        projects: Option<(&dyn ProjectStore, &Path)>,
        worktrees: Option<&dyn HostWorktrees>,
    ) -> Result<(), Status>;

    /// Delete the session's directory alone, for a caller that removed the worktree itself.
    fn delete_session_directory_keeping_worktree(
        &self,
        sessions_base: &Path,
        session_id: &str,
    ) -> Result<(), Status>;
}

/// Where the answer wait a session was launched with is recorded.
pub trait AnswerWaitRecord: Send + Sync {
    /// Record `wait` as the answer wait of the session in `session_dir`.
    fn record_answer_wait(&self, session_dir: &Path, wait: Duration) -> std::io::Result<()>;
}

/// What a session host asks of its session records, given as one object.
pub trait SessionRecords:
    SessionLabels + SessionCatalog + SessionDeletion + AnswerWaitRecord
{
}
