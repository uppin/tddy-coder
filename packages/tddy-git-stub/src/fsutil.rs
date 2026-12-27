//! Filesystem operations shared across the crate.

use std::fs;

use crate::fail::R;

/// Remove a directory tree; a path that is already gone counts as removed.
pub(crate) fn remove_dir(path: &std::path::Path) -> R<()> {
    match fs::remove_dir_all(path) {
        Ok(()) => Ok(()),
        Err(e) if e.kind() == std::io::ErrorKind::NotFound => Ok(()),
        Err(e) => Err(e.into()),
    }
}
