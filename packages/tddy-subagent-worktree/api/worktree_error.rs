//! Why a conversation's worktree operation failed.

use std::fmt;
use std::path::PathBuf;

/// A git or filesystem failure, naming what was attempted.
#[derive(Debug)]
pub enum WorktreeError {
    /// `git <args>` exited unsuccessfully.
    Git { args: Vec<String>, stderr: String },
    /// A filesystem operation failed.
    Io {
        context: String,
        source: std::io::Error,
    },
    /// The session worktree is not a git checkout.
    NotARepository(PathBuf),
}

impl fmt::Display for WorktreeError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            Self::Git { args, stderr } => {
                write!(f, "git {} failed: {}", args.join(" "), stderr.trim())
            }
            Self::Io { context, source } => write!(f, "{context}: {source}"),
            Self::NotARepository(path) => {
                write!(f, "{} is not a git worktree", path.display())
            }
        }
    }
}

impl std::error::Error for WorktreeError {
    fn source(&self) -> Option<&(dyn std::error::Error + 'static)> {
        match self {
            Self::Io { source, .. } => Some(source),
            _ => None,
        }
    }
}
