//! The values of the start ledger, what an orchestrator polls while a session it asked for is being
//! started, and the ports that open a ledger, read a start from it and begin a recorded one.

use std::path::Path;
use std::pin::Pin;
use std::sync::Arc;

use async_trait::async_trait;
use futures_util::Stream;
use serde::{Deserialize, Serialize};
use tddy_fs_contract::Fs;
use tddy_service_interface::proto::session::StartSessionEvent;

pub const GET_SESSION_START: &str = "GetSessionStart";
pub const CANCEL_SESSION_START: &str = "CancelSessionStart";

/// The most remote calls one start's record keeps; past it the oldest are dropped.
pub const MAX_REMOTE_CALLS: usize = 50;

/// What the caller of an asynchronous start is handed back at once.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartHandle {
    /// The ledger key `GetSessionStart` and `CancelSessionStart` take.
    pub start_id: String,
    /// The background task the start runs as, on `daemon_instance_id`.
    pub task_id: String,
    pub daemon_instance_id: String,
}

/// Where a start is.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum StartState {
    Running,
    Succeeded,
    Failed,
    Cancelled,
}

/// The step a start last reported (`StartPhase`), by its name: `clone`, `worktree`,
/// `semantic_index`, `agent` or `key_unlock`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartStep {
    pub step: String,
    /// `running` between the step's begin and end, `done` after its end.
    pub status: String,
    /// What the step waits on, as its begin said — `waiting for the passphrase of <key> on
    /// <machine>` for `key_unlock`. Absent when the step said nothing more than its name.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub detail: Option<String>,
}

/// The latest `git clone --progress` line a start reported.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartCloneProgress {
    pub stage: String,
    pub percent: u32,
}

/// One start, as `GetSessionStart` answers it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct StartLedgerRecord {
    pub start_id: String,
    pub task_id: String,
    pub daemon_instance_id: String,
    pub state: StartState,
    pub step: Option<StartStep>,
    pub clone_progress: Option<StartCloneProgress>,
    /// Set once the start succeeded.
    pub session_id: Option<String>,
    /// The started session's branch and worktree, as the host running it lists them; set with
    /// `session_id` (the start's own result carries neither).
    pub branch: Option<String>,
    pub worktree: Option<String>,
    /// Why the start failed or was cancelled.
    pub error: Option<String>,
    pub updated_at_unix_ms: u64,
    /// The started session's name, as the host running it lists it; set with `session_id` when the
    /// session has one. Defaulted, so a record written before names existed still reads.
    #[serde(default)]
    pub display_name: Option<String>,
    /// The start's remote calls, oldest first, at most [`MAX_REMOTE_CALLS`]. Defaulted, so a
    /// record written before the log existed still reads.
    #[serde(default)]
    pub remote_calls: Vec<RemoteCallRecord>,
    /// The start's remote calls that have begun and not yet ended, oldest first: added by a
    /// `remote_call_activity` `started`, its `last_stderr` replaced by each `stderr_line`, removed by
    /// the `remote_call` with the same `call_id`. A start that died mid-call keeps the call here.
    /// Defaulted, so a record written before it existed still reads.
    #[serde(default)]
    pub in_flight_remote_calls: Vec<InFlightRemoteCall>,
    /// The commit the started session's worktree was cut from, set with `session_id`
    /// (`#orchestra` 4/9). Defaulted, so a record written before it existed still reads.
    #[serde(default)]
    pub base_commit: Option<String>,
    /// How many commits `base_commit` was behind its remote tip when the worktree was cut, set with
    /// `base_commit`.
    #[serde(default)]
    pub base_behind: Option<u32>,
}

/// A started session as the host running it lists it: what its record carries beside its id.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StartedSessionListing {
    pub branch: String,
    pub worktree: String,
    /// Empty for a session with no name.
    pub display_name: String,
}

/// Looks up a started session as the host running it lists it, for the record's branch, worktree
/// and name. The drain asks once, when the start succeeds, before the record is written as
/// succeeded, so a reader never sees a session without its branch.
#[async_trait]
pub trait StartedSessionDetails: Send + Sync {
    /// `session_id` as `daemon_instance_id` lists it, or `None` when that host does not list it.
    async fn listing(
        &self,
        daemon_instance_id: &str,
        session_id: &str,
    ) -> Option<StartedSessionListing>;
}

/// How a remote call of a start ended.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum RemoteCallOutcome {
    /// The command ran and exited; `exit_code` says with what.
    Exited,
    /// The command was still running at its deadline and was stopped.
    TimedOut,
    /// The transport could not reach the target; nothing ran.
    Unreachable,
    /// The agent launch call: its command started and keeps running (`#start-tab` 2/8).
    Attached,
}

/// One command a start ran on its target, as `GetSessionStart` lists it.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct RemoteCallRecord {
    /// The target, as its transport names it.
    pub host: String,
    /// The caller's command, truncated; never a credential.
    pub command: String,
    pub duration_ms: u64,
    pub outcome: RemoteCallOutcome,
    /// Only for [`RemoteCallOutcome::Exited`].
    pub exit_code: Option<i32>,
    /// The tail of the command's stderr for a call that failed; empty otherwise.
    pub stderr_tail: String,
}

/// A remote call the start began and has not yet ended, as `GetSessionStart` lists it: what a start
/// that dies mid-call names as the thing it was waiting on.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct InFlightRemoteCall {
    /// The id its `remote_call_activity` events and its ending `remote_call` carry.
    pub call_id: u64,
    /// The target, as its transport names it.
    pub host: String,
    /// The caller's command, truncated; never a credential.
    pub command: String,
    /// The last stderr line the call wrote, scrubbed; empty until it writes one.
    pub last_stderr: String,
}

/// The events of a start, as `StreamStartSession` answers them.
pub type StartEvents =
    Pin<Box<dyn Stream<Item = Result<StartSessionEvent, tddy_rpc::Status>> + Send>>;

/// The starts one orchestrator session asked for.
#[async_trait]
pub trait SessionStartLedger: Send + Sync {
    /// The record of `start_id`, or an error naming it when this ledger has none.
    fn read(&self, start_id: &str) -> anyhow::Result<StartLedgerRecord>;

    /// Read `events` up to the start's first event and return its handle, keeping the rest
    /// recorded in the background; `details` looks up the started session's branch and worktree.
    /// A stream that fails before naming its task is the start's refusal, returned as the error.
    async fn begin(
        &self,
        events: StartEvents,
        details: Option<Arc<dyn StartedSessionDetails>>,
    ) -> Result<StartHandle, String>;
}

/// Opens the ledger of a session, its interrupted starts recovered. The program's wiring injects
/// the implementation.
pub trait StartLedgers: Send + Sync {
    /// The ledger kept in `session_dir`, its records read and written through `fs`.
    fn recovered_in_session_dir(
        &self,
        session_dir: &Path,
        fs: Arc<dyn Fs>,
    ) -> anyhow::Result<Arc<dyn SessionStartLedger>>;
}
