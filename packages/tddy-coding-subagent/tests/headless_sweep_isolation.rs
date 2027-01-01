//! Unit tests proving `sweep_headless_dirs_on` isolates per-entry I/O failures so one broken
//! headless conversation directory never aborts cleanup for healthy siblings
//! (`#session-isolation` 5/5).

use std::io;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_coding_subagent_headless_files::headless_files::claim_headless_conversation_dir_on;
use tddy_coding_subagent_headless_files::headless_files::headless_conversation_dir;
use tddy_coding_subagent_headless_files::headless_files::sweep_headless_dirs_on;
use tddy_fs_testing::{Fs, FsMetadata, MemFs};

#[derive(Debug)]
struct FailingRemoveDirFs {
    inner: MemFs,
    fail_remove_dir: PathBuf,
}

impl Fs for FailingRemoveDirFs {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        self.inner.read(path)
    }
    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        self.inner.read_to_string(path)
    }
    fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        self.inner.write(path, contents)
    }
    fn create_new(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        self.inner.create_new(path, contents)
    }
    fn create_new_with_mode(&self, path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
        self.inner.create_new_with_mode(path, contents, mode)
    }
    fn append(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        self.inner.append(path, contents)
    }
    fn write_atomic(&self, path: &Path, contents: &[u8], mode: Option<u32>) -> io::Result<()> {
        self.inner.write_atomic(path, contents, mode)
    }
    fn create_dir_all_with_mode(&self, path: &Path, mode: u32) -> io::Result<()> {
        self.inner.create_dir_all_with_mode(path, mode)
    }
    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        self.inner.create_dir_all(path)
    }
    fn hard_link(&self, original: &Path, link: &Path) -> io::Result<()> {
        self.inner.hard_link(original, link)
    }
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.inner.copy(from, to)
    }
    fn remove_file(&self, path: &Path) -> io::Result<()> {
        self.inner.remove_file(path)
    }
    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        self.inner.remove_dir(path)
    }
    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        if path == self.fail_remove_dir {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                "injected remove_dir_all failure",
            ));
        }
        self.inner.remove_dir_all(path)
    }
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        self.inner.rename(from, to)
    }
    fn metadata_follow(&self, path: &Path) -> io::Result<FsMetadata> {
        self.inner.metadata_follow(path)
    }
    fn metadata(&self, path: &Path) -> io::Result<FsMetadata> {
        self.inner.metadata(path)
    }
    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        self.inner.read_dir(path)
    }
    fn set_mode(&self, path: &Path, mode: u32) -> io::Result<()> {
        self.inner.set_mode(path, mode)
    }
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        self.inner.canonicalize(path)
    }
}

#[test]
fn a_failing_headless_conversation_directory_does_not_stop_sweeping_healthy_siblings() {
    // Given — two headless conversations owned by this daemon, where removing the first fails
    let data_dir = Path::new("/tddy-data");
    let broken_dir = headless_conversation_dir(data_dir, "00-broken");
    let healthy_dir = headless_conversation_dir(data_dir, "01-healthy");
    let fs = FailingRemoveDirFs {
        inner: MemFs::new(),
        fail_remove_dir: broken_dir.clone(),
    };
    claim_headless_conversation_dir_on(&fs, &broken_dir, "daemon-a").expect("claim broken");
    claim_headless_conversation_dir_on(&fs, &healthy_dir, "daemon-a").expect("claim healthy");

    // When — sweeping headless conversations for this daemon
    let swept = sweep_headless_dirs_on(&fs, data_dir, "daemon-a")
        .expect("a per-entry failure must not abort the whole sweep");

    // Then — the healthy sibling is still swept and removed
    assert_eq!(swept, vec!["01-healthy".to_string()]);
    assert!(!fs.exists(&healthy_dir));
}
