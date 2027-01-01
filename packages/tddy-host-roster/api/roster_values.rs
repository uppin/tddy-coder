//! What a roster shows.

use tddy_host_service_api::api::host_lifecycle::HostLifecycleState;

/// The kind of host an entry is.
#[derive(
    Debug, Clone, Copy, PartialEq, Eq, PartialOrd, Ord, serde::Serialize, serde::Deserialize,
)]
#[serde(rename_all = "snake_case")]
pub enum RosterHostKind {
    Daemon,
    Ssh,
    Coder,
    Vm,
}

/// Where an entry came from.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterOrigin {
    /// Derived from these sessions (the session itself, its children, its work items' sessions).
    Auto { via_sessions: Vec<String> },
    /// Added by hand.
    Manual { added_unix_ms: u64 },
}

/// One host on a roster.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterEntry {
    pub host_id: String,
    pub label: String,
    pub kind: RosterHostKind,
    pub origin: RosterOrigin,
}

/// A host's free disk.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct HostDisk {
    pub free_bytes: u64,
    pub total_bytes: u64,
    pub low: bool,
    pub observed_unix_ms: u64,
}

/// A host's disk as the roster shows it.
#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub enum DiskReading {
    /// Measured through the host's probe.
    Measured(HostDisk),
    /// The daemon behind the host predates the disk probe: it answers — the host stays
    /// reachable — but it cannot report disk until that daemon is updated.
    NeedsNewerDaemon,
    /// Never measured, or the host's state does not allow measuring it.
    #[default]
    NotMeasured,
}

/// Whether a host answers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum Reachability {
    Reachable,
    /// In the probe's or provider's words.
    Unreachable(String),
    /// Not probed yet.
    Unknown,
}

/// A host's running lifecycle task.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RunningTaskRef {
    pub task_id: String,
    pub daemon_instance_id: String,
    pub kind: String,
}

/// One entry with its live state.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterHostView {
    pub entry: RosterEntry,
    pub reachability: Reachability,
    pub lifecycle: Option<HostLifecycleState>,
    pub running_task: Option<RunningTaskRef>,
    pub disk: DiskReading,
}

/// Why a roster call did not happen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RosterError {
    UnknownHost(String),
    /// The caller does not own the session.
    NotOwner(String),
    NoSuchSession(String),
    /// The host has no cached launch scripts, so there is nothing to install.
    NoLaunchScripts(String),
    Store(String),
    Source(String),
}

impl std::fmt::Display for RosterError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownHost(id) => write!(f, "unknown host {id}"),
            Self::NotOwner(session) => write!(f, "session {session} is not yours"),
            Self::NoSuchSession(session) => write!(f, "no session {session}"),
            Self::NoLaunchScripts(host) => {
                write!(f, "host {host} has no cached launch scripts")
            }
            Self::Store(why) => write!(f, "hosts roster: {why}"),
            Self::Source(why) => write!(f, "hosts roster source: {why}"),
        }
    }
}

impl std::error::Error for RosterError {}
