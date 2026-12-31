//! The exec plan of the runner's `--exec-plan <file>` mode: the values a launcher writes as JSON and
//! the runner reads.

use std::collections::BTreeMap;
use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// One process the runner execs, fully rendered by the host.
#[derive(Debug, Clone, Default, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecPlan {
    /// The argv, `argv[0]` the binary as the jail reaches it.
    pub argv: Vec<String>,
    /// Set on the process on top of the jail's env. `TDDY_SECRET_<NAME>` entries name secret files
    /// and are resolved, never passed through.
    pub env: BTreeMap<String, String>,
    /// Written before the spawn, each at its jail path.
    pub files: Vec<ExecPlanFile>,
    /// Point the process at the runner's egress shim (`HTTPS_PROXY` and friends, both casings).
    pub egress_shim: bool,
}

/// A file an [`ExecPlan`] writes before its process starts.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct ExecPlanFile {
    pub path: PathBuf,
    pub contents: Vec<u8>,
}
