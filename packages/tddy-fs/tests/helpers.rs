//! The read-side helpers over the port, driven with `MemFs`.

use std::path::{Path, PathBuf};

use tddy_fs::MemFs;
use tddy_fs::{first_existing_file, regular_files_in, Fs};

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
    let files = regular_files_in(&tddy_fs::DiskFs, &listing_dir);

    // Then the symlink is followed and reported with its target's byte length
    assert_eq!(files, vec![(link, 6)]);
}
