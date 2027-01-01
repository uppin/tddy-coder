//! The launch scripts cached for hosts, and the port a launch reads them through.

use std::path::Path;

use crate::api::roster_values::RosterError;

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

/// The launch scripts cached for one repository's worktrees on one host
/// (#host-launch 5/5), keyed by the repository's key.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct WorktreeLaunchScriptSet {
    pub host_id: String,
    pub repo_key: String,
    #[serde(default)]
    pub scripts: Vec<HostLaunchScript>,
}

/// The launch scripts cached in a tddy home, for a launch to read.
pub trait CachedLaunchScripts: Send + Sync {
    /// The sets cached per host. `Err` when the file cannot be read or parsed, never an empty
    /// answer.
    fn host_scripts(&self, tddy_home: &Path) -> Result<Vec<HostLaunchScriptSet>, RosterError>;

    /// The sets cached per host and repository. `Err` as above.
    fn worktree_scripts(
        &self,
        tddy_home: &Path,
    ) -> Result<Vec<WorktreeLaunchScriptSet>, RosterError>;
}
