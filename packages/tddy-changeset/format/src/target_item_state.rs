//! The item-state file a session on a Coder target keeps (`#queue-truth` 5/12): where no daemon runs,
//! the target side rewrites `.tddy/item-state.json` whole, atomically, and the daemon holding the
//! session reads it. Latest state wins: a missed read loses nothing.

use crate::changeset::BadgeTone;

/// The file, relative to the session's worktree on the target.
pub const TARGET_STATE_FILE: &str = ".tddy/item-state.json";

/// The format version this reader understands.
pub const TARGET_STATE_VERSION: u32 = 1;

/// One signal the target reports.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TargetSignal {
    pub key: String,
    pub text: String,
    pub tone: BadgeTone,
}

/// The file's content: `{ "version": 1, "written_at_unix_ms": …, "signals": [ … ] }`.
#[derive(Debug, Clone, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct TargetStateFile {
    pub version: u32,
    pub written_at_unix_ms: u64,
    #[serde(default)]
    pub signals: Vec<TargetSignal>,
}

/// Why a state file was not read.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum TargetStateError {
    /// A version this reader does not know — refused loudly, never guessed at.
    UnknownVersion(u32),
    /// Not the format at all.
    Malformed(String),
}

impl std::fmt::Display for TargetStateError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::UnknownVersion(v) => write!(
                f,
                "{TARGET_STATE_FILE}: version {v}, this daemon reads version {TARGET_STATE_VERSION}"
            ),
            Self::Malformed(reason) => write!(f, "{TARGET_STATE_FILE}: {reason}"),
        }
    }
}

/// Read a state file's text. The version is read first, so a file of a version this reader does not
/// know is refused as such — whatever else its shape holds — and never guessed at.
pub fn parse_target_state(text: &str) -> Result<TargetStateFile, TargetStateError> {
    let value: serde_json::Value =
        serde_json::from_str(text).map_err(|e| TargetStateError::Malformed(e.to_string()))?;
    let version = value
        .get("version")
        .and_then(serde_json::Value::as_u64)
        .ok_or_else(|| TargetStateError::Malformed("no numeric \"version\"".to_string()))?;
    if version != u64::from(TARGET_STATE_VERSION) {
        return Err(TargetStateError::UnknownVersion(
            u32::try_from(version).unwrap_or(u32::MAX),
        ));
    }
    serde_json::from_value(value).map_err(|e| TargetStateError::Malformed(e.to_string()))
}
