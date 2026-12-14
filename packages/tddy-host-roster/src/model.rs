//! What a roster holds and shows.

use tddy_host_service::host_lifecycle::HostLifecycleState;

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

/// A host added by hand, as `host-roster.yaml` keeps it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManualHost {
    pub host_id: String,
    pub label: String,
    pub kind: RosterHostKind,
    pub added_unix_ms: u64,
}

/// One bash launch script cached for a host (#host-launch 1/5): its file name on the
/// target, the exact body, the SHA-256 of that body and when it was last put.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostLaunchScript {
    pub name: String,
    pub body: String,
    pub sha256: String,
    pub updated_unix_ms: u64,
    /// The hash of the copy last installed on the host (#host-launch 2/5); `None` when
    /// this exact body was never installed there.
    #[serde(default)]
    pub installed_sha256: Option<String>,
}

impl HostLaunchScript {
    /// Whether the copy on the host is this exact body.
    pub fn is_installed(&self) -> bool {
        self.installed_sha256.as_deref() == Some(self.sha256.as_str())
    }
}

/// The launch scripts cached for one host, by host id — manual and automatic entries
/// alike, so the set sits beside `manual` rather than inside it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct HostLaunchScriptSet {
    pub host_id: String,
    #[serde(default)]
    pub scripts: Vec<HostLaunchScript>,
}

/// The SHA-256 of `body`'s exact bytes, lowercase hex — how a cached script and the
/// copy installed on its host are compared.
pub fn launch_script_sha256(body: &str) -> String {
    use sha2::Digest as _;
    let digest = sha2::Sha256::digest(body.as_bytes());
    digest.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// The launch scripts cached for one repository's worktrees on one host
/// (#host-launch 5/5), keyed by [`repo_key_for`].
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorktreeLaunchScriptSet {
    pub host_id: String,
    pub repo_key: String,
    #[serde(default)]
    pub scripts: Vec<HostLaunchScript>,
}

/// The key a repository's worktree scripts are cached under: its clone URL with the
/// scheme, user and `.git` suffix removed and the rest lower-cased, so the https,
/// ssh and git spellings of one repository share one set.
pub fn repo_key_for(clone_url: &str) -> String {
    let without_scheme = match clone_url.split_once("://") {
        Some((_scheme, rest)) => rest.to_string(),
        None => clone_url.to_string(),
    };
    let without_user = match without_scheme.split_once('@') {
        Some((_user, rest)) if !rest.starts_with('/') => rest.to_string(),
        _ => without_scheme,
    };
    let host_and_path = without_user.replacen(':', "/", 1);
    let trimmed = host_and_path.trim_end_matches('/').trim_end_matches(".git");
    trimmed.to_lowercase()
}

/// `host-roster.yaml`: the manual entries and the ids of removed entries.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RosterRecord {
    #[serde(default)]
    pub manual: Vec<ManualHost>,
    /// Removed entries; an automatic entry whose id is here is not listed.
    #[serde(default)]
    pub removed: Vec<String>,
    /// Launch scripts cached per host id (#host-launch 1/5).
    #[serde(default)]
    pub launch_scripts: Vec<HostLaunchScriptSet>,
    /// Worktree launch scripts cached per host and repository (#host-launch 5/5).
    #[serde(default)]
    pub worktree_scripts: Vec<WorktreeLaunchScriptSet>,
    /// Keys a newer writer left that this version does not know; carried through
    /// a rewrite so an update never drops them.
    #[serde(default, flatten)]
    pub extra: serde_yaml::Mapping,
}

/// One automatic host, as a session source reports it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AutoHost {
    pub host_id: String,
    pub label: String,
    pub kind: RosterHostKind,
    pub via_session: String,
}

/// What the host directory knows of a host id a person wants to add.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HostDescription {
    pub label: String,
    pub kind: RosterHostKind,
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

/// A change of a session's roster: the views before and after, and the host a manual add put on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterUpdate {
    pub session_id: String,
    pub previous: Vec<RosterHostView>,
    pub current: Vec<RosterHostView>,
    pub manual_add: Option<String>,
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
