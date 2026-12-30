//! Opening the shells of this host's OS users.

use std::path::PathBuf;
use std::sync::Arc;

use tddy_remote_shell_contract::RemoteShell;

/// Opens the shells of this host's OS users.
pub trait UserShells: std::fmt::Debug + Send + Sync {
    /// Whether the shells run through `tddy-supervisor`.
    fn is_supervised(&self) -> bool;

    /// `os_user`'s shell. Every command sees `SSH_AUTH_SOCK=<agent_socket>` when one is given.
    fn shell_for(&self, os_user: &str, agent_socket: Option<PathBuf>) -> Arc<dyn RemoteShell>;
}
