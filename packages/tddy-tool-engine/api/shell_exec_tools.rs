//! The port that runs one exec tool through a shell.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell_contract::RemoteShell;
use tddy_task_api::api::Tasks;
use tddy_tool_engine_contract::ToolOutcome;

/// One exec-tool call on a checkout that is reached through a shell.
pub struct ShellExecToolCall<'a> {
    /// The checkout's absolute path behind the shell.
    pub root: &'a str,
    pub tool_name: &'a str,
    pub args_json: &'a str,
    /// The registry the call is observable in as a task.
    pub tasks: &'a dyn Tasks,
    pub session_id: &'a str,
}

/// Runs exec tools through a shell: an ssh target's, or another OS user's on this host. The
/// program's wiring injects the implementation.
#[async_trait]
pub trait ShellExecTools: Send + Sync {
    /// Run `call` over `shell`. A failure of the shell is the outcome; the call never runs on this
    /// process's own files.
    async fn execute_over(
        &self,
        shell: Arc<dyn RemoteShell>,
        call: ShellExecToolCall<'_>,
    ) -> ToolOutcome;
}
