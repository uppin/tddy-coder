//! The port that builds the reach of one orchestrator call: the roots it may read.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;
use tddy_fs_contract::Fs;
use tddy_git_exec_contract::GitProgram;
use tddy_tool_engine_contract::ToolOutcome;
use tddy_worktree_service_api::api::worktree_files::WorktreeFiles;

/// What a reach is built over.
pub struct ReachRoots {
    pub home: PathBuf,
    pub roots: Vec<PathBuf>,
    /// Other tddy worktrees: readable only where git lists the path.
    pub worktrees: Option<ReachWorktrees>,
}

/// Worktrees readable only through git's listing, and the git that lists them.
pub struct ReachWorktrees {
    pub git: GitProgram,
    pub roots: Vec<PathBuf>,
}

/// Builds a reach; symlinks in the roots are resolved here, once.
pub trait SessionReaches: Send + Sync {
    fn over(&self, roots: ReachRoots) -> Arc<dyn SessionReach>;
}

/// The roots one orchestrator call may read.
#[async_trait]
pub trait SessionReach: Send + Sync {
    /// Every root besides the home and the worktrees, in the order given.
    fn roots(&self) -> &[PathBuf];
    /// `arg_path` as an absolute path inside the reach, or the refusal.
    fn resolve(&self, arg_path: &str) -> Result<PathBuf, String>;
    /// Refuse `path` when it is in a worktree git does not list.
    fn check_listed(&self, files: Option<&dyn WorktreeFiles>, path: &Path) -> Result<(), String>;
    /// The worktree root an LSP call of `args` runs on, among this reach and `added_roots`.
    fn lsp_root_for(
        &self,
        fs: &dyn Fs,
        args: &serde_json::Value,
        added_roots: &[PathBuf],
    ) -> Result<PathBuf, String>;
    /// Run a reach tool (`Read`, `Grep`, `Glob`).
    async fn execute(
        &self,
        fs: &dyn Fs,
        files: Option<&dyn WorktreeFiles>,
        tool_name: &str,
        args_json: &str,
    ) -> ToolOutcome;
}
