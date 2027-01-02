//! Language-server extension point.
//!
//! The tool-call relay deliberately has **no** dependency on `tddy-lsp` or `tddy-build`. This is
//! the port, [`LspExecutor`], and its query value. The process-wide slot a session's host registers
//! its executor in is the relay implementation's (`tddy_toolcall::toolcall::lsp`).

use std::path::Path;
use std::sync::Arc;

/// Finds the language-server executor of this process, when one is registered by the time of the call.
pub type LspExecutorLookup = Arc<dyn Fn() -> Option<Arc<dyn LspExecutor>> + Send + Sync>;

/// A position-based query for definition / references / hover / symbols.
#[derive(Debug, Clone)]
pub struct LspQuery {
    /// Build target id the query is scoped to, e.g. `"packages/foo:binary"`.
    pub target: String,
    /// Repo-relative file path.
    pub file: String,
    /// Zero-based line.
    pub line: u32,
    /// Zero-based character.
    pub character: u32,
    /// Query string for workspace-symbol lookups (ignored by the position ops).
    pub symbol_query: Option<String>,
}

/// Serves language-server queries against a repository. Implemented in the binaries on top
/// of `tddy-lsp`. Methods are synchronous and return the language-agnostic JSON payload the
/// MCP tools relay verbatim; implementations that need an async runtime block internally
/// (callers invoke them off the async executor via `spawn_blocking`).
pub trait LspExecutor: Send + Sync {
    /// Whether any language server can be served for this repo (gates MCP tool exposure).
    fn is_available(&self, repo_dir: &Path) -> bool;

    /// Diagnostics for a query's document.
    fn diagnostics(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;

    /// Go-to-definition for a query.
    fn definition(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;

    /// Find-references for a query.
    fn references(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;

    /// Hover for a query.
    fn hover(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;

    /// Document/workspace symbols for a query.
    fn symbols(&self, repo_dir: &Path, query: &LspQuery) -> Result<serde_json::Value, String>;

    /// Workspace-wide diagnostics (no target/file) — backs the workspace-level `ReadLints`
    /// tool. Returns `{"lints":[…]}`.
    fn workspace_diagnostics(&self, repo_dir: &Path) -> Result<serde_json::Value, String>;
}
