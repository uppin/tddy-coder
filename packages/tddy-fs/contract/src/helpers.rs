//! Reusable read-side helpers built strictly over [`Fs`].

use std::path::{Path, PathBuf};

use crate::{Fs, FsKind};

/// Returns the first candidate path that exists and resolves (following symlinks) to a regular
/// file.
pub fn first_existing_file(
    fs: &dyn Fs,
    candidates: impl IntoIterator<Item = PathBuf>,
) -> Option<PathBuf> {
    for path in candidates {
        let is_file = fs
            .metadata_follow(&path)
            .map(|m| m.kind == FsKind::File)
            .unwrap_or(false);
        if is_file {
            log::info!("[tddy_fs] first_existing_file: {:?}", path);
            return Some(path);
        }
    }
    log::debug!("[tddy_fs] first_existing_file: no candidate found");
    None
}

/// Returns `(path, len)` for every entry in `dir` that resolves (following symlinks) to a regular
/// file. A missing or unreadable directory yields an empty list rather than an error.
pub fn regular_files_in(fs: &dyn Fs, dir: &Path) -> Vec<(PathBuf, u64)> {
    let Ok(entries) = fs.read_dir(dir) else {
        log::debug!(
            "regular_files_in: no directory at {} — empty listing",
            dir.display()
        );
        return Vec::new();
    };

    let mut files = Vec::new();
    for path in entries {
        let Ok(metadata) = fs.metadata_follow(&path) else {
            log::warn!(
                "regular_files_in: metadata unavailable for {} — skipping",
                path.display()
            );
            continue;
        };
        if metadata.kind != FsKind::File {
            log::debug!(
                "regular_files_in: skipping non-regular entry {}",
                path.display()
            );
            continue;
        }
        files.push((path, metadata.len));
    }

    log::debug!(
        "regular_files_in: {} file(s) under {}",
        files.len(),
        dir.display()
    );
    files
}
