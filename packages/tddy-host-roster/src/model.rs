//! What a roster holds. What it shows, and why a call failed, is in the crate's interface.

use tddy_host_roster_api::api::roster_values::{RosterHostKind, RosterHostView};

/// A host added by hand, as `host-roster.yaml` keeps it.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct ManualHost {
    pub host_id: String,
    pub label: String,
    pub kind: RosterHostKind,
    pub added_unix_ms: u64,
}

/// `host-roster.yaml`: the manual entries and the ids of removed entries. Launch scripts live in
/// the tddy home's `hosts/launch-scripts.yaml` ([`crate::LaunchScriptRecord`]), not here.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct RosterRecord {
    #[serde(default)]
    pub manual: Vec<ManualHost>,
    /// Removed entries; an automatic entry whose id is here is not listed.
    #[serde(default)]
    pub removed: Vec<String>,
    /// Keys this version does not read — a newer writer's, or the `launch_scripts` and
    /// `worktree_scripts` an older version cached per session — carried through a rewrite so an
    /// update never drops them.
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

/// A change of a session's roster: the views before and after, and the host a manual add put on it.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct RosterUpdate {
    pub session_id: String,
    pub previous: Vec<RosterHostView>,
    pub current: Vec<RosterHostView>,
    pub manual_add: Option<String>,
}
