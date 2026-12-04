//! What the roster reads through.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_remote_shell::RemoteShell;

use crate::model::{AutoHost, HostDescription, HostDisk, RosterError, RosterHostKind};

/// The automatic hosts of a session.
#[async_trait]
pub trait RosterSessionSource: Send + Sync {
    async fn auto_hosts(
        &self,
        sessions_base: &std::path::Path,
        session_id: &str,
    ) -> Result<Vec<AutoHost>, RosterError>;
}

/// What a person can add: known daemon hosts and the derived hosts of each parent.
#[async_trait]
pub trait HostDirectory: Send + Sync {
    async fn describe(&self, subject: &str, host_id: &str) -> Result<HostDescription, RosterError>;
}

/// A host's free disk, measured now.
#[async_trait]
pub trait DiskProbe: Send + Sync {
    async fn free_disk(
        &self,
        subject: &str,
        host_id: &str,
        kind: RosterHostKind,
    ) -> Result<HostDisk, String>;
}

/// The remote shell of an SSH / Coder / VM host, for the person `subject`.
#[async_trait]
pub trait ShellForHost: Send + Sync {
    async fn shell_for(&self, subject: &str, host_id: &str)
        -> Result<Arc<dyn RemoteShell>, String>;
}

/// A daemon host's free disk: this daemon's own, or another's through `GetHostDisk`.
#[async_trait]
pub trait DaemonDiskSource: Send + Sync {
    async fn disk_of(&self, daemon_instance_id: &str) -> Result<HostDisk, String>;
}

/// The wall clock, in unix milliseconds; tests hand in a manual one.
pub trait RosterClock: Send + Sync {
    fn now_unix_ms(&self) -> u64;
}
