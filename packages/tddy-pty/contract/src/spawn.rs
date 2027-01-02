//! What a PTY is spawned from, and what the spawn reports.

use std::future::Future;
use std::path::PathBuf;
use std::pin::Pin;
use std::sync::{Arc, Mutex};

use portable_pty::{MasterPty, PtySize};
use tddy_task_handle::TaskId;

use crate::exit_status::ExitCodeInOutput;

/// Default terminal size for spawned PTY sessions.
pub const DEFAULT_TERM_ROWS: u16 = 24;
pub const DEFAULT_TERM_COLS: u16 = 220;

/// Specification for spawning a process inside a PTY.
///
/// `argv` and `env` are final: the caller has already applied any host-specific transforms (e.g.
/// a `setpriv` privilege-drop front, per-user `HOME`/`PATH`) before constructing this spec.
#[derive(Debug, Clone)]
pub struct PtySpawnSpec {
    pub argv: Vec<String>,
    pub worktree_path: PathBuf,
    pub session_id: String,
    pub terminal_id: String,
    pub kind: String,
    /// Environment variables set on the spawned process, on top of what `env_base` starts it from.
    pub env: Vec<(String, String)>,
    /// What the child starts from before `env` is applied (`#agent-tools 28/28`).
    pub env_base: PtyEnvBase,
    /// How the command's status is read from a child that does not exit with it (a transport
    /// client); `None` when the child's own status is the command's.
    pub exit_code_in_output: Option<ExitCodeInOutput>,
}

/// What a PTY child's environment starts from before its spec's `env` is applied.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum PtyEnvBase {
    /// The spawning process's environment, minus the GitHub token variables: a user's terminal.
    #[default]
    Inherited,
    /// Nothing: the child sees only the spec's `env` and the terminal's own `TERM`/`COLORTERM`,
    /// which stand over any the `env` names — an agent, whose whole environment the caller built
    /// from the allow-list (`tddy_agent_backend::agent_env`).
    Cleared,
}

/// Work to finish when a process has exited and its output is complete, run with the task's id
/// **before** the terminal's control leaves the [`PtyRegistry`](super::PtyRegistry) — so whoever finds the terminal
/// absent from the registry can rely on the work being done. The runtime knows nothing of what the
/// work is.
pub type PtyExitHook = Box<dyn FnOnce(TaskId) -> Pin<Box<dyn Future<Output = ()> + Send>> + Send>;

/// Ready signal emitted once the PTY is open and the child has been spawned.
pub struct PtyReady {
    pub pid: u32,
    pub master: Arc<Mutex<Box<dyn MasterPty + Send>>>,
    pub current_size: Arc<Mutex<PtySize>>,
}
