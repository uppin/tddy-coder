//! What the roster reads through.

use std::sync::Arc;

use async_trait::async_trait;
use tddy_host_roster_api::api::roster_values::{HostDisk, RosterError, RosterHostKind};
use tddy_remote_shell_api::api::RemoteShell;

use crate::model::{AutoHost, HostDescription};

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

/// Why a host's disk could not be measured.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum DiskProbeFailure {
    /// The probe could not run or its answer could not be read, in its own words — the host shows
    /// as unreachable with this reason.
    Unreachable(String),
    /// The daemon behind the host answered that it does not know the disk method: its build
    /// predates it. The host is there and answers, so this is a compatibility state — the roster
    /// asks for a newer daemon at the disk's place, and never calls the host unreachable.
    OlderDaemon,
}

impl std::fmt::Display for DiskProbeFailure {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::Unreachable(why) => f.write_str(why),
            Self::OlderDaemon => f.write_str("the daemon predates the disk probe"),
        }
    }
}

/// A host's free disk, measured now.
#[async_trait]
pub trait DiskProbe: Send + Sync {
    async fn free_disk(
        &self,
        subject: &str,
        host_id: &str,
        kind: RosterHostKind,
    ) -> Result<HostDisk, DiskProbeFailure>;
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
    async fn disk_of(&self, daemon_instance_id: &str) -> Result<HostDisk, DiskProbeFailure>;
}

/// The wall clock, in unix milliseconds; tests hand in a manual one.
pub trait RosterClock: Send + Sync {
    fn now_unix_ms(&self) -> u64;
}
