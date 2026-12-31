//! Why a worktree was not removed or cleaned, and whether one is on disk.

use std::path::Path;

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum RemoveWorktreeError {
    GitFailed { message: String },
    NotListed,
    CannotRemovePrimary,
    Io(String),
}

impl std::fmt::Display for RemoveWorktreeError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::GitFailed { message } => f.write_str(message),
            Self::NotListed => f.write_str("the path is not one of the repository's worktrees"),
            Self::CannotRemovePrimary => {
                f.write_str("the repository's main worktree is never removed")
            }
            Self::Io(message) => write!(f, "git could not run: {message}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub enum CleanWorktreeError {
    GitFailed { message: String },
    NotListed,
    CannotCleanPrimary,
    Io(String),
}

/// The refusal of a host that was given no worktree operations: `what` names the work it therefore
/// did not do.
#[must_use]
pub fn no_worktree_operations(what: &str) -> tddy_rpc::Status {
    tddy_rpc::Status::failed_precondition(format!(
        "this daemon was given no worktree operations, so {what} was not done"
    ))
}

/// Whether `path` is on disk. Only "no such file" is absence: a path that cannot be looked at (a
/// parent that cannot be searched) is the error, never read as gone.
pub fn path_is_present_on(
    fs: &dyn tddy_fs_contract::Fs,
    path: &Path,
) -> Result<bool, RemoveWorktreeError> {
    // `metadata`, as before: the question stays about the name itself, so a dangling link
    // counts as present and is removed as a link rather than reported missing.
    match fs.metadata(path) {
        Ok(_) => Ok(true),
        Err(error) if error.kind() == std::io::ErrorKind::NotFound => Ok(false),
        Err(error) => Err(RemoveWorktreeError::Io(format!(
            "{} cannot be looked at: {error}",
            path.display()
        ))),
    }
}
