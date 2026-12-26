//! The git program, as a value: whoever spawns git is handed one, and never chooses it.

use std::path::{Path, PathBuf};

/// The environment variable that overrides the git executable. Named here so that whoever spawns a
/// process that resolves git again can pass the selection on; reading it is `tddy-git-exec`'s.
pub const GIT_BIN_ENV: &str = "TDDY_GIT_BIN";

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

/// Answers which git to run, each time one is needed: what a host hands a subsystem that outlives
/// a single operation, so a selection that names no git is still refused where git was wanted.
pub type GitResolver = std::sync::Arc<dyn Fn() -> std::io::Result<GitProgram> + Send + Sync>;
