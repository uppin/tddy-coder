//! A streamed spawn: one binary as another OS user, its stderr reported line by line.

use std::collections::BTreeMap;
use std::path::PathBuf;

use crate::api::error::SupervisorError;

/// Spawn a binary as another OS user, its stderr streamed line by line.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SpawnStreamedRequest {
    /// Must be mapped in `users.yaml`.
    pub os_user: String,
    /// Must resolve under `SpawnPolicy::exec_roots`.
    pub tool_path: PathBuf,
    pub args: Vec<String>,
    pub env: BTreeMap<String, String>,
    pub working_dir: Option<PathBuf>,
    /// Name of an existing scope to place the child in before `exec`.
    pub scope: Option<String>,
}

/// One event of a streamed spawn: `Started`, then one `Line` per line of stderr, then `Exited`.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StreamedEvent {
    Started { pid: u32 },
    Line { line: String },
    Exited(StreamedExit),
}

/// How a streamed child ended. `code` is `None` when a signal ended the child.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct StreamedExit {
    pub code: Option<i32>,
    pub stderr_tail: String,
}

/// The events of one streamed spawn. Dropping the receiver stops the child.
pub type StreamedEvents = tokio::sync::mpsc::Receiver<Result<StreamedEvent, SupervisorError>>;
