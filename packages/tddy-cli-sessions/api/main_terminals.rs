use std::path::{Path, PathBuf};
use std::sync::Arc;

use async_trait::async_trait;

use super::{ExitHook, SessionTerminal};

/// A session's main terminal, its argv already rendered by the launcher that owns the template.
pub struct RenderedMain {
    /// Registered as the session's tool label (`<id>-cli`).
    pub session_type: String,
    /// The terminal's working directory.
    pub worktree_path: PathBuf,
    pub model: String,
    pub argv: Vec<String>,
    /// The prompt `argv` ends with, when it carries one: `flags` go before it.
    pub prompt: Option<String>,
    pub flags: Vec<String>,
    /// The agent's whole environment.
    pub env: Vec<(String, String)>,
    /// The session's owner, or `None` to run as the daemon.
    pub os_user: Option<String>,
    /// Runs once the process has exited, before its terminal is deregistered.
    pub on_exit: Option<ExitHook>,
}

/// What spawns and records the main terminals of sessions.
#[async_trait]
pub trait MainTerminals: Send + Sync {
    /// Spawn `main` as `session_id`'s main terminal.
    async fn spawn_main(
        &self,
        session_id: &str,
        main: RenderedMain,
    ) -> anyhow::Result<Arc<dyn SessionTerminal>>;

    /// Record the running main of `session_id` where a stopped session's history is read from,
    /// under `tddy_data_dir`. Recording again replaces the earlier registration.
    async fn record_main(&self, session_id: &str, tddy_data_dir: &Path);
}
