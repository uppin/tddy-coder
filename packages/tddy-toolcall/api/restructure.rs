//! Restructure extension point: the `restructure_*` session tools.
//!
//! An agent restructures a session's worktree through six tool calls — `restructure_load`,
//! `restructure_check`, `restructure_apply`, `restructure_status`, `restructure_plans` and
//! `restructure_anchors` — relayed to the host over the session-tool transport exactly like the
//! `Lsp*` tools, and answered there against the warm index the daemon manages.
//!
//! This module is the port, mirroring [`super::lsp`]: the tool names, the env var the host sets
//! when it can serve them, the env gate, and the [`RestructureExecutor`] trait. The process-wide
//! slot is the relay implementation's (`tddy_toolcall::toolcall::restructure`). The executor
//! itself lives with the index client (`tddy_lsp_executor::restructure_via_index`), so neither
//! `tddy-tool-engine` nor the in-jail `tddy-tools` takes on the restructure engine as a dependency.

use std::path::Path;

/// Env var the host sets per session when it can serve the `restructure_*` tools (it manages a warm
/// index). Its presence (non-empty) gates whether the tools are exposed to the agent — the
/// `TDDY_LSP_TOOLS` precedent.
pub const RESTRUCTURE_TOOLS_ENV: &str = "TDDY_RESTRUCTURE_TOOLS";

/// The six restructure tool names, in catalog order.
pub const RESTRUCTURE_TOOL_NAMES: [&str; 6] = [
    "restructure_load",
    "restructure_check",
    "restructure_apply",
    "restructure_status",
    "restructure_plans",
    "restructure_anchors",
];

/// Whether the restructure tools should be exposed for this session (the `TDDY_RESTRUCTURE_TOOLS`
/// gate). A blank value counts as unset.
pub fn restructure_tools_enabled() -> bool {
    std::env::var(RESTRUCTURE_TOOLS_ENV).is_ok_and(|value| !value.trim().is_empty())
}

/// Answers the `restructure_*` tools for a session's worktree.
///
/// `worktree` is the root the host resolved from the session — never a path the jail supplied. Every
/// plan or file path in `args` is resolved inside it, and refused when it leaves it, before the index
/// is asked. The answer is the tool's structured JSON result; an `Err` is a refusal the agent reads.
#[async_trait::async_trait]
pub trait RestructureExecutor: Send + Sync {
    async fn execute(
        &self,
        worktree: &Path,
        tool_name: &str,
        args: &serde_json::Value,
    ) -> Result<serde_json::Value, String>;
}
