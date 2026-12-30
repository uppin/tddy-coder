//! The spawn requests and replies a caller of the privileged surface names.
//!
//! Every request names *what* the caller wants, never *how* to get it. There is no field for a
//! uid, a cgroup path, or a mount flag — those are resolved by the supervisor against its
//! root-owned policy, so a compromised daemon cannot widen its own grant by lying.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// Spawn a tool as another OS user.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnSessionRequest {
    /// Must be mapped in `users.yaml`.
    pub os_user: String,
    /// Must resolve under `SpawnPolicy::exec_roots`.
    pub tool_path: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    /// Name of an existing scope to place the child in before `exec`.
    #[serde(default)]
    pub scope: Option<String>,
}

/// Spawn a binary as another OS user, its stdio relayed over a socket the caller owns.
///
/// Gated like [`SpawnSessionRequest`], under the same exec roots.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnRelayedRequest {
    /// Must be mapped in `users.yaml`.
    pub os_user: String,
    /// Must resolve under `SpawnPolicy::exec_roots`.
    pub tool_path: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    /// The caller's listening socket: absolute, owned by the caller's uid.
    pub relay_socket: PathBuf,
    /// Optional second caller-owned listening socket for the child's stderr.
    /// When `None`, stderr is logged to the supervisor journal instead of relayed.
    #[serde(default)]
    pub stderr_socket: Option<PathBuf>,
    /// Name of an existing scope to place the child in before `exec`.
    #[serde(default)]
    pub scope: Option<String>,
}

/// Spawn a binary as another OS user attached to a supervisor-allocated PTY, handing the PTY
/// master descriptor back to the caller over `pty_socket` via `SCM_RIGHTS`.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnPtyRequest {
    /// Must be mapped in `users.yaml`.
    pub os_user: String,
    /// Must resolve under `SpawnPolicy::exec_roots`.
    pub tool_path: PathBuf,
    #[serde(default)]
    pub args: Vec<String>,
    #[serde(default)]
    pub env: BTreeMap<String, String>,
    #[serde(default)]
    pub working_dir: Option<PathBuf>,
    /// The caller's listening unix socket: absolute, owned by the caller's uid.
    pub pty_socket: PathBuf,
    /// Initial terminal rows.
    pub rows: u16,
    /// Initial terminal columns.
    pub cols: u16,
    /// Name of an existing scope to place the child in before `exec`.
    #[serde(default)]
    pub scope: Option<String>,
}

/// A process the supervisor spawned on the caller's behalf.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SpawnedProcess {
    pub pid: u32,
}

/// Liveness of a session the supervisor spawned.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
pub enum SessionState {
    Running,
    Exited,
}

/// What became of a session.
///
/// The supervisor reaps its own children, so it is the only process that can answer this — the
/// daemon cannot `waitpid` a process it did not fork. It retains the status of an exited session
/// until asked, because the caller's poll always arrives after the reap.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct SessionStatus {
    pub pid: u32,
    pub state: SessionState,
    /// Set once the session has exited. `None` while it runs, and also when it was killed by a
    /// signal rather than exiting with a code.
    #[serde(default)]
    pub exit_code: Option<i32>,
}
