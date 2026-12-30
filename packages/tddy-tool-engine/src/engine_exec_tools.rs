//! The engine behind the [`ExecTools`] port.

use async_trait::async_trait;
use tddy_tool_engine_api::api::exec_tools::{ExecToolCall, ExecTools};

use crate::ToolOutcome;

/// Runs each call through [`crate::execute_tool_with_env`].
pub struct EngineExecTools;

#[async_trait]
impl ExecTools for EngineExecTools {
    async fn execute(&self, call: ExecToolCall<'_>) -> ToolOutcome {
        crate::execute_tool_with_env(
            call.fs,
            call.worktree_root,
            call.tool_name,
            call.args_json,
            call.tasks,
            call.session_id,
            call.extra_env,
        )
        .await
    }
}
