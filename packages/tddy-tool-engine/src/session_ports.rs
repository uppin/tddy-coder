//! The engine behind the [`ProjectHomeTools`], [`SessionReaches`] and [`TerminalTyping`] ports.

use std::path::{Path, PathBuf};
use std::sync::Arc;
use std::time::SystemTime;

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_tool_engine_api::api::lsp_roots::LspRootPort;
use tddy_tool_engine_api::api::project_home_tools::{
    HomeToolCall, LspRootToolCall, ProjectHomeHost, ProjectHomeTools,
};
use tddy_tool_engine_api::api::reach::{ReachRoots, SessionReach, SessionReaches};
use tddy_tool_engine_api::api::typing::{TerminalTyping, TypingTerminal};
use tddy_tool_engine_session_tools::tool_rules::{
    is_automation_tool, is_metrics_tool, is_project_home_watch_stream_tool,
    is_project_home_watch_tool,
};
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

use crate::automation_tools::execute_automation_tool;
use crate::lsp_root_tools::{execute_lsp_root_tool, lsp_root_for_on};
use crate::metrics_tools::execute_metrics_tool;
use crate::project_home_answer_tools::{
    execute_project_home_answer_tool, is_project_home_answer_tool,
};
use crate::project_home_inbox_tools::{
    execute_project_home_inbox_tool, is_project_home_inbox_tool,
};
use crate::project_home_lifecycle_tools::{
    execute_project_home_lifecycle_tool, is_project_home_lifecycle_tool,
};
use crate::project_home_notify_tools::{
    execute_project_home_notify_tool, is_project_home_notify_tool,
};
use crate::project_home_terminal_tools::{
    execute_project_home_terminal_tool, is_project_home_terminal_tool,
};
use crate::project_home_tools::execute_project_home_tool;
use crate::project_home_turn_tools::{execute_project_home_turn_tool, is_project_home_turn_tool};
use crate::project_home_watch_stream_tools::execute_project_home_watch_stream_tool;
use crate::project_home_watch_tools::execute_project_home_watch_tool;
use crate::reach::{execute_in_reach_on, ReadReach};
use crate::terminal_keys::{encode_typing, type_into, EchoWait};
use crate::ToolOutcome;

/// Dispatches a project main's tools to their families.
pub(crate) struct EngineProjectHomeTools;

#[async_trait]
impl ProjectHomeTools for EngineProjectHomeTools {
    async fn execute(&self, host: &dyn ProjectHomeHost, call: HomeToolCall<'_>) -> ToolOutcome {
        let HomeToolCall {
            fs,
            home,
            tool_name: name,
            args_json: args,
        } = call;
        if is_project_home_notify_tool(name) {
            execute_project_home_notify_tool(host, home, name, args).await
        } else if is_project_home_answer_tool(name) {
            execute_project_home_answer_tool(host, home, name, args).await
        } else if is_project_home_inbox_tool(name) {
            execute_project_home_inbox_tool(host, home, name, args).await
        } else if is_project_home_watch_stream_tool(name) {
            execute_project_home_watch_stream_tool(host, home, name, args).await
        } else if is_project_home_watch_tool(name) {
            execute_project_home_watch_tool(host, home, name, args).await
        } else if is_automation_tool(name) {
            execute_automation_tool(host, home, name, args).await
        } else if is_metrics_tool(name) {
            execute_metrics_tool(host, home, name, args, SystemTime::now()).await
        } else if is_project_home_turn_tool(name) {
            execute_project_home_turn_tool(host, home, name, args).await
        } else if is_project_home_lifecycle_tool(name) {
            execute_project_home_lifecycle_tool(host, home, name, args).await
        } else if is_project_home_terminal_tool(name) {
            execute_project_home_terminal_tool(host, home, name, args).await
        } else {
            match host.git_program() {
                Ok(git) => execute_project_home_tool(&git, fs, host, home, name, args).await,
                Err(e) => {
                    let message = e.to_string();
                    ToolOutcome {
                        result_json: serde_json::json!({ "error": message }).to_string(),
                        is_error: true,
                        error_message: message,
                        job_id: String::new(),
                        job_running: false,
                    }
                }
            }
        }
    }

    async fn execute_lsp_root(
        &self,
        roots: &dyn LspRootPort,
        call: LspRootToolCall<'_>,
    ) -> ToolOutcome {
        execute_lsp_root_tool(roots, call.caller, call.tool_name, call.args_json).await
    }
}

/// Builds the engine's [`ReadReach`].
pub(crate) struct EngineReaches;

impl SessionReaches for EngineReaches {
    fn over(&self, roots: ReachRoots) -> Arc<dyn SessionReach> {
        let reach = ReadReach::new(roots.home, roots.roots);
        Arc::new(match roots.worktrees {
            Some(worktrees) => reach.with_worktrees(worktrees.git, worktrees.roots),
            None => reach,
        })
    }
}

#[async_trait]
impl SessionReach for ReadReach {
    fn roots(&self) -> &[PathBuf] {
        ReadReach::roots(self)
    }

    fn resolve(&self, arg_path: &str) -> Result<PathBuf, String> {
        ReadReach::resolve(self, arg_path)
    }

    fn check_listed(&self, files: Option<&dyn WorktreeFiles>, path: &Path) -> Result<(), String> {
        ReadReach::check_listed(self, files, path)
    }

    fn lsp_root_for(
        &self,
        fs: &dyn Fs,
        args: &serde_json::Value,
        added_roots: &[PathBuf],
    ) -> Result<PathBuf, String> {
        lsp_root_for_on(fs, args, self, added_roots)
    }

    async fn execute(
        &self,
        fs: &dyn Fs,
        files: Option<&dyn WorktreeFiles>,
        tool_name: &str,
        args_json: &str,
    ) -> ToolOutcome {
        execute_in_reach_on(fs, files, self, tool_name, args_json).await
    }
}

/// Types into a terminal with the engine's key encoding and echo wait.
pub(crate) struct EngineTyping;

#[async_trait]
impl TerminalTyping for EngineTyping {
    async fn paste_and_submit(
        &self,
        terminal: &dyn TypingTerminal,
        text: &str,
        submit_key: &str,
        bracketed_paste: bool,
    ) -> Result<Option<bool>, String> {
        let typing = encode_typing(Some(text), &[submit_key.to_string()], bracketed_paste)?;
        let typed = type_into(terminal, typing, &EchoWait::default())
            .await
            .map_err(|e| e.to_string())?;
        Ok(typed.echo_seen)
    }
}
