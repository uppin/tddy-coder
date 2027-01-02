//! The port that runs one exec tool.

use std::path::Path;

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_task_api::api::Tasks;
use tddy_tool_engine_contract::ToolOutcome;

/// One exec-tool call.
pub struct ExecToolCall<'a> {
    /// The filesystem the tool reads and writes through.
    pub fs: &'a dyn Fs,
    /// The root every path argument is confined to.
    pub worktree_root: &'a Path,
    pub tool_name: &'a str,
    pub args_json: &'a str,
    /// The registry the call is observable in as a task.
    pub tasks: &'a dyn Tasks,
    pub session_id: &'a str,
    /// Laid over the environment of the commands the tool spawns.
    pub extra_env: &'a [(String, String)],
}

/// Runs exec tools. The program's wiring injects the implementation.
#[async_trait]
pub trait ExecTools: Send + Sync {
    /// Run `call`; a failure is an outcome the caller reads, never a panic.
    async fn execute(&self, call: ExecToolCall<'_>) -> ToolOutcome;
}
