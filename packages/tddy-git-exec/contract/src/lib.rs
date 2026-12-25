//! The git program, as a value: whoever spawns git is handed one, and never chooses it.

use std::path::{Path, PathBuf};

/// A resolved git executable.
///
/// Resolution (`TDDY_GIT_BIN`, else `git` on `PATH`) is `tddy-git-exec`'s; this type only carries its
/// answer.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct GitProgram(PathBuf);

impl GitProgram {
    /// The program at `path`, taken as resolved.
    pub fn new(path: impl Into<PathBuf>) -> Self {
        GitProgram(path.into())
    }

    pub fn path(&self) -> &Path {
        &self.0
    }

    /// A `std::process::Command` on this program.
    pub fn command(&self) -> std::process::Command {
        std::process::Command::new(&self.0)
    }

    /// A `tokio::process::Command` on this program.
    #[cfg(feature = "tokio")]
    pub fn tokio_command(&self) -> tokio::process::Command {
        tokio::process::Command::new(&self.0)
    }
}
