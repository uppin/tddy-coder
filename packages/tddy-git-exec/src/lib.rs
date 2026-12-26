//! The one place that decides which `git` executable runs (`#bazel-rust-2` 3/19).
//!
//! Every crate that spawns git builds its command here. With [`GIT_BIN_ENV`] unset the program is
//! plain `git`, found on `PATH` exactly as before. With it set, the program is that path: a relative
//! path is resolved once against the directory the process started in (Bazel passes runfiles-relative
//! paths, and a test may change directory later), and a path that is missing or not an executable file
//! is an error naming the variable — never a fall back to `git` on `PATH`.

use std::ffi::OsString;
use std::fmt;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

pub use tddy_git_exec_contract::GitProgram;

#[cfg(feature = "testing")]
pub mod testing;

/// The environment variable that overrides the git executable.
pub const GIT_BIN_ENV: &str = "TDDY_GIT_BIN";

/// Why [`GIT_BIN_ENV`] names no usable git executable.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum GitProgramError {
    /// The variable names a path where nothing exists.
    Missing { path: PathBuf },
    /// The variable names something that is not an executable file (a directory, or a file without
    /// an execute bit).
    NotExecutable { path: PathBuf },
}

impl fmt::Display for GitProgramError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        match self {
            GitProgramError::Missing { path } => write!(
                f,
                "{GIT_BIN_ENV}={}: no such file — the git executable it names does not exist (no fall back to `git` on PATH)",
                path.display()
            ),
            GitProgramError::NotExecutable { path } => write!(
                f,
                "{GIT_BIN_ENV}={}: not an executable file (no fall back to `git` on PATH)",
                path.display()
            ),
        }
    }
}

impl std::error::Error for GitProgramError {}

/// For the call sites whose own result is an `io::Result`: a bad [`GIT_BIN_ENV`] fails the way an
/// unspawnable git does, with a message naming the variable.
impl From<GitProgramError> for std::io::Error {
    fn from(error: GitProgramError) -> Self {
        let kind = match error {
            GitProgramError::Missing { .. } => std::io::ErrorKind::NotFound,
            GitProgramError::NotExecutable { .. } => std::io::ErrorKind::PermissionDenied,
        };
        std::io::Error::new(kind, error)
    }
}

/// The git program for a given value of [`GIT_BIN_ENV`], resolving a relative path against `start_dir`.
///
/// `None` (the variable is unset) is plain `git`.
pub fn resolve_git_program(
    value: Option<OsString>,
    start_dir: &Path,
) -> Result<PathBuf, GitProgramError> {
    let Some(value) = value else {
        return Ok(PathBuf::from("git"));
    };
    let named = PathBuf::from(value);
    let path = if named.is_absolute() {
        named
    } else {
        start_dir.join(named)
    };
    match std::fs::metadata(&path) {
        Err(_) => Err(GitProgramError::Missing { path }),
        Ok(meta) if is_executable_file(&meta) => Ok(path),
        Ok(_) => Err(GitProgramError::NotExecutable { path }),
    }
}

#[cfg(unix)]
fn is_executable_file(meta: &std::fs::Metadata) -> bool {
    use std::os::unix::fs::PermissionsExt;
    meta.is_file() && meta.permissions().mode() & 0o111 != 0
}

#[cfg(not(unix))]
fn is_executable_file(meta: &std::fs::Metadata) -> bool {
    meta.is_file()
}

/// The directory this process started in, captured at first use: a relative [`GIT_BIN_ENV`] means
/// relative to it even after a test changes the working directory.
fn start_dir() -> &'static Path {
    static START_DIR: OnceLock<PathBuf> = OnceLock::new();
    START_DIR.get_or_init(|| std::env::current_dir().unwrap_or_else(|_| PathBuf::from("/")))
}

/// The git program to run now: [`GIT_BIN_ENV`] read on every call, so a test that changes it for its
/// own duration (`tddy-testing-commons::git_stub::real_git_interop` or `path_git_for_this_test`)
/// does not leak the change into the next test of the same process. A relative value resolves
/// against the directory the process started in, captured once at first use.
pub fn git_program() -> Result<PathBuf, GitProgramError> {
    resolve_git_program(std::env::var_os(GIT_BIN_ENV), start_dir())
}

/// [`git_program`] as the value a crate that spawns git takes from its caller.
pub fn resolved_git_program() -> Result<GitProgram, GitProgramError> {
    git_program().map(GitProgram::new)
}

/// A `std::process::Command` on [`git_program`].
pub fn git_command() -> Result<std::process::Command, GitProgramError> {
    resolved_git_program().map(|git| git.command())
}

/// A `tokio::process::Command` on [`git_program`].
#[cfg(feature = "tokio")]
pub fn tokio_git_command() -> Result<tokio::process::Command, GitProgramError> {
    resolved_git_program().map(|git| git.tokio_command())
}
