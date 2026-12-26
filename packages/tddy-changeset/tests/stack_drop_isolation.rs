//! Unit tests proving `drop_old_project_stack_records_on` isolates per-project I/O failures so one
//! failing project's `stacks/` removal never aborts cleanup for healthy sibling projects
//! (`#session-isolation` 5/5).

use std::io;
use std::path::{Path, PathBuf};

use pretty_assertions::assert_eq;
use tddy_changeset::session_work_queue::drop_old_project_stack_records_on;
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
                "injected stacks remove_dir_all failure",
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
fn a_failing_project_stacks_directory_does_not_stop_dropping_healthy_siblings() {
    // Given — two projects with legacy `stacks/` directories where removing the first fails
    let projects_dir = Path::new("/tddy-data/projects");
    let broken_stacks = projects_dir.join("proj-00-broken/stacks");
    let healthy_stacks = projects_dir.join("proj-01-healthy/stacks");
    let fs = FailingRemoveDirFs {
        inner: MemFs::new(),
        fail_remove_dir: broken_stacks.clone(),
    };
    fs.create_dir_all(&broken_stacks).expect("broken stacks");
    fs.write(&broken_stacks.join("0190.yaml"), b"stack_id: '0190'\n")
        .expect("broken record");
    fs.create_dir_all(&healthy_stacks).expect("healthy stacks");
    fs.write(&healthy_stacks.join("0191.yaml"), b"stack_id: '0191'\n")
        .expect("healthy record");

    // When — dropping legacy project stack records
    let dropped = drop_old_project_stack_records_on(&fs, projects_dir)
        .expect("a per-project failure must not abort dropping healthy siblings");

    // Then — the healthy sibling project's `stacks/` directory is dropped
    assert_eq!(dropped, 1);
    assert!(!fs.exists(&healthy_stacks));
}
