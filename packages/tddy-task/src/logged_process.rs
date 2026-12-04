//! A task body that runs one program and streams its stdout and stderr lines into the task's line
//! log as they are produced.
//!
//! It takes its environment from its caller — `env_clear` plus an explicit `env` — and adds
//! nothing, so a caller never inherits the daemon's environment by accident. It is not a git runner.
//!
//! Exit status `n` → `Completed { exit_code: Some(n) }`; a spawn failure → `Failed`; a cancel →
//! the process is terminated and the task ends `Cancelled`.

use std::ffi::OsString;
use std::path::PathBuf;

use async_trait::async_trait;

use crate::task::{TaskBody, TaskContext, TaskStatus};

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

#[async_trait]
impl TaskBody for LoggedProcess {
    async fn run(self: Box<Self>, ctx: TaskContext) -> TaskStatus {
        let _ = ctx;
        todo!("TODO(task-log): implement")
    }
}
