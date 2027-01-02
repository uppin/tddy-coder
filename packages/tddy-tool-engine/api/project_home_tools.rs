//! The port that runs a project's main's tools, and the LSP root tools, against a host.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_worktree_service_rules::session_target::HomeCaller;

use crate::api::automation::AutomationToolPort;
use crate::api::lsp_roots::LspRootPort;
use crate::api::metrics::MetricsToolPort;
use crate::api::project_home_answer::ProjectHomeAnswerPort;
use crate::api::project_home_inbox::ProjectHomeInboxPort;
use crate::api::project_home_lifecycle::ProjectHomeLifecyclePort;
use crate::api::project_home_notify::ProjectHomeNotifyPort;
use crate::api::project_home_terminal::ProjectHomeTerminalPort;
use crate::api::project_home_turn::ProjectHomeTurnPort;
use crate::api::project_home_watch::{ProjectHomeWatchPort, ProjectHomeWatchStreamPort};

/// Everything the host answers a main's tools from.
pub trait ProjectHomeHost:
    ProjectHomeAnswerPort
    + ProjectHomeInboxPort
    + ProjectHomeLifecyclePort
    + ProjectHomeNotifyPort
    + ProjectHomeTerminalPort
    + ProjectHomeTurnPort
    + ProjectHomeWatchPort
    + ProjectHomeWatchStreamPort
    + AutomationToolPort
    + MetricsToolPort
{
}

impl<T> ProjectHomeHost for T where
    T: ProjectHomeAnswerPort
        + ProjectHomeInboxPort
        + ProjectHomeLifecyclePort
        + ProjectHomeNotifyPort
        + ProjectHomeTerminalPort
        + ProjectHomeTurnPort
        + ProjectHomeWatchPort
        + ProjectHomeWatchStreamPort
        + AutomationToolPort
        + MetricsToolPort
{
}

/// One call of a project-home, automation or metrics tool.
pub struct HomeToolCall<'a> {
    pub fs: &'a Arc<dyn Fs>,
    pub home: &'a HomeCaller,
    pub tool_name: &'a str,
    pub args_json: &'a str,
}

/// One call of `AddLspRoot`, `RemoveLspRoot` or `ListLspRoots`.
pub struct LspRootToolCall<'a> {
    pub caller: &'a HomeCaller,
    pub tool_name: &'a str,
    pub args_json: &'a str,
}

/// Runs a main's tools. The program's wiring injects the implementation.
#[async_trait]
pub trait ProjectHomeTools: Send + Sync {
    /// Run a project-home, automation or metrics tool against `host`.
    async fn execute(&self, host: &dyn ProjectHomeHost, call: HomeToolCall<'_>) -> ToolOutcome;
    /// Run `AddLspRoot`, `RemoveLspRoot` or `ListLspRoots` against `roots`.
    async fn execute_lsp_root(
        &self,
        roots: &dyn LspRootPort,
        call: LspRootToolCall<'_>,
    ) -> ToolOutcome;
}
