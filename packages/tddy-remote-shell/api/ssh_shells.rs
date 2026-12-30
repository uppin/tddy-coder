//! The port that opens the OpenSSH transport.

use std::sync::Arc;

use super::RemoteShell;

/// Opens a shell on an ssh `Host` alias.
pub trait SshShells: Send + Sync {
    /// The shell on `alias`; nothing is connected until a command runs.
    fn ssh_shell(&self, alias: &str) -> Arc<dyn RemoteShell>;
}
