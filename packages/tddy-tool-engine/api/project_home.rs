//! What the project-home tools need from their host: [`ProjectHomePort`], and the values it answers.

use std::sync::Arc;

use async_trait::async_trait;
use serde::{Deserialize, Serialize};
use tddy_git_exec_contract::GitProgram;
use tddy_service_interface::proto::session::StopOutcome;
use tddy_tool_engine_contract::DeliveryRoute;
use tddy_worktree_service_api::api::filesystem_space;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;
use tddy_worktree_service_rules::session_git_ops::PushIdentity;
use tddy_worktree_service_rules::session_target::{SessionTarget, TargetRecord};
use tddy_worktree_service_rules::sizes::{WorktreeSizeStatus, WorktreeSnapshotRow};

use crate::api::follow::{SessionActivity, ToolCallBodies, TranscriptItem};
use crate::api::start_ledger::{StartHandle, StartLedgerRecord};
use crate::api::start_options::{StartOptions, StartOptionsQuery};
use crate::api::start_session_args::StartSessionArgs;

/// What the tools need from the daemon.
///
/// Async because the daemon's answers read the session store and start a session on disk. The
/// target records are every session of every project: the resolver, not the port, decides which
/// project a target may be in.
#[async_trait]
pub trait ProjectHomePort: Send + Sync {
    /// The git this daemon runs, which the diff and the branch operations of these tools spawn.
    fn git_program(&self) -> anyhow::Result<GitProgram>;

    /// The git-gated reads of a worktree, which `ReadSessionWorktree` lists and reads through.
    fn worktree_files(&self) -> anyhow::Result<Arc<dyn WorktreeFiles>>;

    /// Every session of `project_id` on this daemon except `home_session_id`.
    async fn list_sessions(
        &self,
        project_id: &str,
        home_session_id: &str,
    ) -> anyhow::Result<Vec<ListedSession>>;

    /// The sessions of `project_id` on every other eligible host, each asked for its own, and the
    /// hosts that did not answer. Empty when the call is not this daemon's to fan out — one that
    /// arrived from a peer — so a listing never recurses.
    async fn list_peer_sessions(
        &self,
        project_id: &str,
        home_session_id: &str,
    ) -> ListProjectSessionsResult;

    /// Begin the session `args` ask for in `project_id`, on the host they name, with
    /// `home_session_id` as its orchestrator. Answers at once with the start's handle; the session
    /// is the start's outcome, read with [`Self::get_session_start`].
    async fn start_session(
        &self,
        project_id: &str,
        home_session_id: &str,
        args: StartSessionArgs,
    ) -> anyhow::Result<StartHandle>;

    /// The record of `start_id`, a start `home_session_id` asked for.
    async fn get_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<StartLedgerRecord>;

    /// Ask the host running `start_id` to stop it; it reads cancelled once it has stopped.
    async fn cancel_session_start(
        &self,
        home_session_id: &str,
        start_id: &str,
    ) -> anyhow::Result<()>;

    /// Every session on this daemon, as [`tddy_worktree_service_rules::session_target`] resolves them.
    async fn target_records(&self) -> anyhow::Result<Vec<TargetRecord>>;

    /// The standing role `session_id` holds on this daemon: `None` for a session that holds none
    /// or is not here. A worktree-writing tool refuses a target holding an orchestrator role,
    /// whose worktree is the project's shared home worktree. A port that reads no roles (a test
    /// double over records) reports none.
    async fn session_role_of(&self, _session_id: &str) -> anyhow::Result<Option<String>> {
        Ok(None)
    }

    /// The git environment `target`'s own commits and pushes run under, from its project's
    /// identity (`#project-home` 7/7). Empty when that identity does not resolve.
    async fn push_identity(&self, target: &SessionTarget) -> anyhow::Result<PushIdentity>;

    /// Run `op` on `target` under `identity` (`#project-home` 7/7).
    async fn run_git_op(
        &self,
        target: SessionTarget,
        op: tddy_worktree_service_rules::session_git_ops::GitOp,
        identity: PushIdentity,
    ) -> Result<
        tddy_worktree_service_rules::session_git_ops::GitOpOutcome,
        tddy_worktree_service_rules::session_git_ops::GitOpError,
    >;

    /// Every worktree of `project_id` on this host, as the Worktrees screen's snapshot has them
    /// (`#start-parity` 3/9).
    async fn list_worktrees(&self, project_id: &str) -> anyhow::Result<Vec<WorktreeEntry>>;

    /// Every call `target` has made and the question it waits on (`#start-parity` 6/9).
    async fn session_activity(&self, target: &SessionTarget) -> anyhow::Result<SessionActivity>;

    /// `target`'s transcript as the Activities view reads it, oldest first, tool bodies stripped;
    /// an item's index is its `seq`.
    async fn session_transcript(
        &self,
        target: &SessionTarget,
    ) -> anyhow::Result<Vec<TranscriptItem>>;

    /// One tool call's whole input and output, or `None` for an id the session never made.
    async fn session_tool_call(
        &self,
        target: &SessionTarget,
        tool_call_id: &str,
    ) -> anyhow::Result<Option<ToolCallBodies>>;

    /// The per-host choices behind `StartSession`'s arguments, as `query` narrows them, for
    /// `project_id`'s stack and branch pickers (`#start-parity` 5/9).
    async fn start_options(
        &self,
        project_id: &str,
        query: StartOptionsQuery,
    ) -> anyhow::Result<StartOptions>;

    /// Stop `target`'s agent as the web UI's Terminate does — SIGTERM, then SIGKILL after the
    /// stop grace — and answer once it is gone, with the termination task and how the agent
    /// ended (`#hard-stop` 1/5). An agent that had already ended answers `AlreadyGone`, which
    /// the tool reports as its "no running agent" error (`#start-parity` 7/9).
    async fn terminate_session(&self, target: &SessionTarget) -> anyhow::Result<TerminationAnswer>;

    /// Queue a size walk for the worktree at `path` of `project_id`, or for every worktree of it
    /// when `path` is `None`, as the Worktrees screen's Refresh does; how many were queued
    /// (`#start-parity` 8/9). A `path` not in the worktree list is an error naming it.
    async fn refresh_worktree_disk_usage(
        &self,
        project_id: &str,
        path: Option<&str>,
    ) -> anyhow::Result<RefreshQueued>;
}

/// One session as `ListProjectSessions` reports it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListedSession {
    pub session_id: String,
    pub branch: String,
    pub worktree: String,
    pub is_active: bool,
    /// The agent status name (`idle`, `running`, `waiting_for_input`, …).
    pub agent_status: String,
    pub pending_elicitation: bool,
    /// The daemon the session runs on, as the eligible-daemon roster names it. A target tool given
    /// this id reaches the session on that host (`#start-parity` 1/9).
    #[serde(default)]
    pub daemon_instance_id: String,
    /// The name the listing host's eligible-daemon roster gives `daemon_instance_id` — the host
    /// label the dashboard shows. Resolved by the host that answers the listing, also for another
    /// host's rows: never what that host says about itself. `null` for a host the roster does not
    /// list.
    #[serde(default)]
    pub host_label: Option<String>,
    /// The name the session was given (`RenameSession`, or `StartSession`'s `display_name`), or
    /// `null` for an unnamed session. Defaulted so a peer that lists no names still answers.
    #[serde(default)]
    pub display_name: Option<String>,
    /// How this session is best messaged (`#orchestra` 7/9); `null` from a peer that does not say.
    #[serde(default)]
    pub delivery_route: Option<DeliveryRoute>,
}

/// What `ListProjectSessions` answers: the project's sessions on every eligible host, and the hosts
/// that did not answer — named rather than silently left out of the list.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct ListProjectSessionsResult {
    pub sessions: Vec<ListedSession>,
    pub unreachable_hosts: Vec<UnreachableHost>,
}

/// An eligible host that did not answer `ListProjectSessions`'s fan-out, and why.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct UnreachableHost {
    pub daemon_instance_id: String,
    pub reason: String,
}

/// One worktree, as the Worktrees screen's row has it.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct WorktreeEntry {
    pub path: String,
    pub branch_label: String,
    /// The last size calculated; `None` when the worktree has never been sized.
    pub disk_bytes: Option<u64>,
    pub changed_files: u32,
    pub lines_added: i64,
    pub lines_removed: i64,
    pub updated_at_unix_ms: i64,
    pub stale: bool,
    /// `none`, `calculating` or `cached`.
    pub size_status: String,
    pub size_calculated_at_unix_ms: i64,
    /// The filesystem holding the worktree, measured where it lives in the same calculation as
    /// `disk_bytes`; `None` when it could not be measured or has never been measured.
    pub filesystem_free_bytes: Option<u64>,
    pub filesystem_total_bytes: Option<u64>,
    /// Free space below [`tddy_worktree_service_api::api::filesystem_space::LOW_FREE_SPACE_BYTES`] — a
    /// worktree's disk is filling up. Unknown free space is never low.
    pub filesystem_space_low: bool,
}

impl From<WorktreeSnapshotRow> for WorktreeEntry {
    fn from(row: WorktreeSnapshotRow) -> Self {
        let calculated_at = row.size.calculated_at_unix_ms.unwrap_or(0);
        Self {
            path: row.diff.path.to_string_lossy().into_owned(),
            branch_label: row.diff.branch_label,
            disk_bytes: row.size.disk_bytes,
            changed_files: row.diff.changed_files,
            lines_added: row.diff.lines_added,
            lines_removed: row.diff.lines_removed,
            updated_at_unix_ms: calculated_at,
            stale: false,
            size_status: size_status_name(row.size.status).to_string(),
            size_calculated_at_unix_ms: calculated_at,
            filesystem_free_bytes: row.size.filesystem_free_bytes,
            filesystem_total_bytes: row.size.filesystem_total_bytes,
            filesystem_space_low: row
                .size
                .filesystem_free_bytes
                .is_some_and(filesystem_space::free_space_is_low),
        }
    }
}

fn size_status_name(status: WorktreeSizeStatus) -> &'static str {
    match status {
        WorktreeSizeStatus::None => "none",
        WorktreeSizeStatus::Calculating => "calculating",
        WorktreeSizeStatus::Cached => "cached",
    }
}

/// What a `TerminateSession` stop ended as: the `terminate_session` task the stop ran as, and
/// how the agent ended (`#hard-stop` 1/5).
#[derive(Debug, Clone, Default)]
pub struct TerminationAnswer {
    /// The `terminate_session` task's id; empty when the stop ran no task.
    pub task_id: String,
    /// How the agent ended. The answer comes only once it is gone.
    pub outcome: StopOutcome,
    /// The capture taken before the kill (`#hard-stop` 2/5); empty when none was.
    pub capture_path: String,
}

/// What a refresh answers at once: how many worktrees it queued a size walk for.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Serialize, Deserialize)]
pub struct RefreshQueued {
    pub queued: usize,
}
