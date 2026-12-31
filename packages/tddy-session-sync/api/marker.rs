//! What a managed mirror records about itself, and why opening or using one failed.

use std::path::PathBuf;

use serde::{Deserialize, Serialize};

/// The file that says "the syncer owns this directory, and for which session".
///
/// Written inside the destination rather than beside it: a marker one directory up would be lost by
/// a move and would make two mirrors under one parent indistinguishable.
pub const MARKER_FILENAME: &str = ".tddy-session-sync.json";

/// What the marker records, which is exactly what the syncer needs to resume without re-deriving
/// anything from the room.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct MirrorMarker {
    pub session_id: String,
    pub daemon_instance_id: String,
    pub project: String,
    /// The last tick whose delta was applied. `0` before any has been.
    #[serde(default)]
    pub last_seq: u64,
    /// The commit the mirror was last reset to.
    #[serde(default)]
    pub last_head_commit: String,
}

/// Why a destination could not be opened, or an operation on it could not complete.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum MirrorError {
    /// The path exists, is non-empty, and carries no marker. Refused rather than adopted.
    NotOwned {
        path: PathBuf,
    },
    /// The path carries a marker for a different session. Refused rather than re-pointed.
    ForeignSession {
        path: PathBuf,
        expected_session_id: String,
        found_session_id: String,
    },
    /// A git command failed. Carries the command and git's own stderr, unabridged — a git error a
    /// mirror swallowed is the failure mode this whole feature exists to avoid.
    Git {
        command: String,
        stderr: String,
    },
    Io {
        path: PathBuf,
        reason: String,
    },
}

impl std::fmt::Display for MirrorError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            MirrorError::NotOwned { path } => write!(
                f,
                "{} is not empty and carries no {MARKER_FILENAME}; \
                 refusing to overwrite a directory this syncer does not own",
                path.display()
            ),
            MirrorError::ForeignSession {
                path,
                expected_session_id,
                found_session_id,
            } => write!(
                f,
                "{} mirrors session {found_session_id}, not {expected_session_id}",
                path.display()
            ),
            MirrorError::Git { command, stderr } => write!(f, "git {command} failed: {stderr}"),
            MirrorError::Io { path, reason } => write!(f, "{}: {reason}", path.display()),
        }
    }
}

impl std::error::Error for MirrorError {}
