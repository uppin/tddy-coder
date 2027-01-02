//! The engine behind the [`ExecTools`] and [`ShellExecTools`] ports, and the value a session host is
//! given them in.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_tool_engine_api::api::exec_tools::{ExecToolCall, ExecTools};
use tddy_tool_engine_api::api::session_tools::SessionTools;
use tddy_tool_engine_api::api::shell_exec_tools::{ShellExecToolCall, ShellExecTools};

use crate::session_ports::{EngineProjectHomeTools, EngineReaches, EngineTyping};
use crate::start_ledger::EngineStartLedgers;
use crate::{EngineOfferedTools, ToolOutcome};

/// Runs each call through [`crate::execute_tool_with_env`], and one over a shell through
/// [`crate::execute_tool_on_shell`].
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

#[async_trait]
impl ShellExecTools for EngineExecTools {
    async fn execute_over(
        &self,
        shell: Arc<dyn tddy_remote_shell_api::api::RemoteShell>,
        call: ShellExecToolCall<'_>,
    ) -> ToolOutcome {
        let shell = crate::RemoteShell::over(shell, call.root);
        // A remote shell reaches the checkout itself: no call over one reads or writes through
        // this process's filesystem.
        crate::shell::execute_tool_on_remote_shell(
            &shell,
            call.tool_name,
            call.args_json,
            call.tasks,
            call.session_id,
        )
        .await
    }
}

/// The engine's ports, as one: what the program's wiring gives a session host.
#[must_use]
pub fn session_tools() -> SessionTools {
    SessionTools {
        local: Arc::new(EngineExecTools),
        over_shell: Arc::new(EngineExecTools),
        offered: Arc::new(EngineOfferedTools),
        starts: Arc::new(EngineStartLedgers),
        project_home: Arc::new(EngineProjectHomeTools),
        reaches: Arc::new(EngineReaches),
        typing: Arc::new(EngineTyping),
    }
}
