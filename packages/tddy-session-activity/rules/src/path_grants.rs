//! An operator-allowed path of an orchestrator session: the grant, and what it allows.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// What a grant allows on its path and everything under it.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum PathGrantMode {
    Read,
    /// Read and write.
    Write,
}

/// One operator-allowed path.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct PathGrant {
    /// An absolute path; the grant covers it and everything under it.
    pub path: PathBuf,
    pub mode: PathGrantMode,
    pub granted_at_unix_ms: u64,
    /// The agent's stated reason, as the operator saw it.
    pub reason: String,
}

/// The name a grant mode goes by on the wire and in the operator's copy: `read` or `write`.
pub fn mode_name(mode: PathGrantMode) -> &'static str {
    match mode {
        PathGrantMode::Read => "read",
        PathGrantMode::Write => "write",
    }
}
