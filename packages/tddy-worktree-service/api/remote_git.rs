//! What the daemon gives the git relay: how a token, a user and a session resolve.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_daemon_kernel_api::api::live_sessions::LiveSessions;
use tddy_worktree_service_rules::pack_execution::PackExecution;

/// Resolves a `session_token` to a GitHub login. The daemon's own resolver verifies the signature
/// under the key the token names, the expiry, and that the token is access-kind.
pub type UserResolver = Arc<dyn Fn(&str) -> Option<String> + Send + Sync>;

/// Resolves an OS user to that user's project registry directory
/// (`~/.tddy/projects/`). Mirrors `DaemonSessionHost`'s sessions-base resolver.
pub type ProjectsDirResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Resolves an OS user to that user's sessions base (`~/.tddy/`). Used to discover SSH-backed
/// sessions when choosing where pack verbs run.
pub type SessionsBaseResolver = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Everything [`PackExecutionResolver`] needs to decide local vs remote pack spawn for one open.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PackExecutionContext {
    pub os_user: String,
    pub project_ref: String,
    pub local_repo_path: PathBuf,
    /// The sessions this daemon holds a live agent for, read just before the resolver runs: the
    /// resolver is synchronous, so the async holders are read for it. A resolver prefers a running
    /// session to a recent one by it.
    pub live_sessions: LiveSessions,
}

/// Maps an admitted open to [`PackExecution`]. Production wiring lists the OS user's sessions and
/// picks an SSH-backed row for the project; tests inject a stub.
pub type PackExecutionResolver = Arc<dyn Fn(PackExecutionContext) -> PackExecution + Send + Sync>;
