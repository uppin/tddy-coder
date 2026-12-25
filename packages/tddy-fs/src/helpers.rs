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

#[cfg(test)]
mod tests {
    use super::*;
    use crate::MemFs;

    #[test]
    fn first_existing_file_returns_first_regular_file_in_candidate_order() {
        // Given a MemFs with a directory first, then two existing regular files
        let fs = MemFs::new();
        let dir_candidate = PathBuf::from("/session/dir-entry");
        let missing_candidate = PathBuf::from("/session/missing.md");
        let first_file = PathBuf::from("/session/first.md");
        let second_file = PathBuf::from("/session/second.md");
        fs.create_dir_all(&dir_candidate).unwrap();
        fs.write(&first_file, b"first").unwrap();
        fs.write(&second_file, b"second").unwrap();

        // When picking the first existing regular file across those candidates
        let chosen = first_existing_file(
            &fs,
            vec![
                missing_candidate,
                dir_candidate,
                first_file.clone(),
                second_file,
            ],
        );

        // Then the missing entry and directory are skipped and the first regular file wins
        assert_eq!(chosen, Some(first_file));
    }

    #[test]
    fn first_existing_file_returns_none_when_no_candidate_is_a_regular_file() {
        // Given a MemFs with only a directory candidate and a missing path
        let fs = MemFs::new();
        let dir_candidate = PathBuf::from("/session/subdir");
        fs.create_dir_all(&dir_candidate).unwrap();

        // When searching candidates that contain no regular file
        let chosen = first_existing_file(
            &fs,
            vec![dir_candidate, PathBuf::from("/session/absent.md")],
        );

        // Then nothing matches
        assert_eq!(chosen, None);
    }

    #[test]
    fn regular_files_in_lists_regular_files_with_sizes_and_skips_directories() {
        // Given a directory holding two regular files and a subdirectory
        let fs = MemFs::new();
        let dir = Path::new("/session/attachments");
        fs.create_dir_all(&dir.join("nested")).unwrap();
        fs.write(&dir.join("alpha.md"), b"abc").unwrap();
        fs.write(&dir.join("beta.bin"), &[1u8, 2, 3, 4, 5]).unwrap();

        // When listing regular files in that directory
        let files = regular_files_in(&fs, dir);

        // Then only regular files are returned with their byte lengths
        assert_eq!(
            files,
            vec![(dir.join("alpha.md"), 3), (dir.join("beta.bin"), 5),]
        );
    }

    #[test]
    fn regular_files_in_returns_empty_for_missing_directory() {
        // Given an empty MemFs with no directory at the requested path
        let fs = MemFs::new();

        // When listing regular files in the missing directory
        let files = regular_files_in(&fs, Path::new("/session/no-such-dir"));

        // Then the listing is empty rather than an error
        assert!(files.is_empty());
    }

    #[cfg(unix)]
    #[test]
    fn regular_files_in_follows_symlinks_to_regular_files() {
        // Given a real directory holding a symlink to an external regular file
        let tmp = tempfile::tempdir().unwrap();
        let target = tmp.path().join("target.txt");
        std::fs::write(&target, b"hello!").unwrap();
        let listing_dir = tmp.path().join("dir");
        std::fs::create_dir_all(&listing_dir).unwrap();
        let link = listing_dir.join("linked.txt");
        std::os::unix::fs::symlink(&target, &link).unwrap();

        // When listing regular files through DiskFs
        let files = regular_files_in(&crate::DiskFs, &listing_dir);

        // Then the symlink is followed and reported with its target's byte length
        assert_eq!(files, vec![(link, 6)]);
    }
}
