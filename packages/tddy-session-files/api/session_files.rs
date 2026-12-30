//! A session's own files, under `artifacts/files/<name>`: the values and the port they are written
//! and listed through. The store stays in `tddy-session-files`.

use std::path::Path;

/// Where session files live, relative to the session directory.
pub const SESSION_FILES_DIR: &str = "artifacts/files";

/// The longest name a session file may have, in bytes.
pub const MAX_SESSION_FILE_NAME: usize = 128;

/// One file in a session's files.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SessionFile {
    pub name: String,
    pub size_bytes: u64,
    pub modified_unix_ms: u64,
}

/// Why a session file was not written.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum SessionFileError {
    BadName(String),
    TooLarge {
        name: String,
        size: usize,
        max: usize,
    },
    Io {
        name: String,
        message: String,
    },
}

impl std::fmt::Display for SessionFileError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        match self {
            Self::BadName(name) => write!(
                f,
                "session file name {name:?} is not one flat file name \
                 (no '/', no '..', no leading '.', 1 to {MAX_SESSION_FILE_NAME} bytes)"
            ),
            Self::TooLarge { name, size, max } => {
                write!(
                    f,
                    "session file {name:?} is {size} bytes; at most {max} are kept"
                )
            }
            Self::Io { name, message } => {
                write!(f, "session file {name:?} could not be written: {message}")
            }
        }
    }
}

impl std::error::Error for SessionFileError {}

/// The files of the session whose directory is given.
pub trait SessionFileStores: Send + Sync {
    /// Write `content` as `name`, replacing a file of that name.
    fn write(
        &self,
        session_dir: &Path,
        name: &str,
        content: &str,
    ) -> Result<SessionFile, SessionFileError>;

    /// Every session file, by name; none when the directory does not exist.
    fn list(&self, session_dir: &Path) -> std::io::Result<Vec<SessionFile>>;
}
