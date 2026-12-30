//! One program to run as a task, and the port that makes the task body running it.

use std::ffi::OsString;
use std::path::PathBuf;

use tddy_task_contract::TaskBody;

/// One program to run as a task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoggedProcess {
    pub program: PathBuf,
    pub args: Vec<OsString>,
    /// Start from an empty environment.
    pub env_clear: bool,
    pub env: Vec<(OsString, OsString)>,
    pub cwd: Option<PathBuf>,
}

/// Makes the task body that runs a program and streams its output lines into the task's log.
pub trait LoggedProcesses: Send + Sync {
    fn body_of(&self, process: LoggedProcess) -> Box<dyn TaskBody>;
}
