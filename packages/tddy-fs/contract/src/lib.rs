//! The filesystem port's contract: what a module may know of the filesystem without depending on
//! the crate that reaches the disk.
//!
//! [`Fs`] is the port, [`FsMetadata`] and [`FsKind`] are what it reports, [`first_existing_file`]
//! and [`regular_files_in`] are queries built over it, and `AsyncFs` (feature `tokio`) is the facade
//! that runs a port's operations on tokio's blocking pool. Nothing here touches the disk: the real
//! adapter (`tddy_fs::DiskFs`) and the in-memory one (`tddy_fs::MemFs`) stay in `tddy-fs`, which
//! re-exports all of this, and a wiring node hands an adapter to the module that asked for the port.

#[cfg(feature = "tokio")]
mod async_fs;
mod helpers;

use std::fmt::Debug;
use std::io;
use std::path::{Path, PathBuf};
use std::time::SystemTime;

#[cfg(feature = "tokio")]
pub use async_fs::AsyncFs;
pub use helpers::{first_existing_file, regular_files_in};

/// What [`Fs::metadata`] reports about a path.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FsMetadata {
    pub kind: FsKind,
    pub len: u64,
    /// Unix permission bits; `None` on platforms without them.
    pub mode: Option<u32>,
    pub modified: Option<SystemTime>,
    /// Owning user id; `None` on platforms without one. The daemon's socket and `users.yaml`
    /// guards refuse files owned by anyone outside an allowed set, so ownership travels with
    /// the stat rather than through a second platform call.
    pub uid: Option<u32>,
    /// Device and inode: the identity a socket server compares to notice its file was replaced
    /// or removed. `None` on platforms without them.
    pub dev: Option<u64>,
    pub ino: Option<u64>,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FsKind {
    File,
    Dir,
    Symlink,
    /// A unix-domain socket file: what the daemon binds, and what a stale-socket clear must
    /// check for before removing anything.
    Socket,
}

/// The filesystem port. Object safe: hold it as `Arc<dyn Fs>`.
pub trait Fs: Send + Sync + Debug {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>>;
    /// The bytes of `path` from `offset` to its end — what a tail reads to pick up what was
    /// appended since its last read, without reading the rest again. An `offset` past the end
    /// reads nothing. The default reads the whole file and slices it; adapters that can seek
    /// override it.
    fn read_from(&self, path: &Path, offset: u64) -> io::Result<Vec<u8>> {
        let bytes = self.read(path)?;
        let start = usize::try_from(offset)
            .unwrap_or(usize::MAX)
            .min(bytes.len());
        Ok(bytes[start..].to_vec())
    }
    fn read_to_string(&self, path: &Path) -> io::Result<String>;
    /// Plain write (truncating). Prefer [`Fs::write_atomic`] for anything a crash must not lose.
    fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()>;
    /// Create `path` holding `contents`, failing with [`io::ErrorKind::AlreadyExists`] when
    /// anything — a file, directory or symlink — already exists there: an exclusive create, so
    /// a concurrent creator cannot slip between the existence check and the creation. The loser
    /// leaves the stored bytes untouched. Parents are not created; create them first.
    fn create_new(&self, path: &Path, contents: &[u8]) -> io::Result<()>;
    /// [`Fs::create_new`] with the file created at exactly `mode`, never wider, not even
    /// briefly: the mode is given to the creation, not applied afterwards. For files whose
    /// contents are credentials from the first byte.
    fn create_new_with_mode(&self, path: &Path, contents: &[u8], mode: u32) -> io::Result<()>;
    fn append(&self, path: &Path, contents: &[u8]) -> io::Result<()>;
    /// Replace `path` with `contents` so a reader sees the whole old or the whole new file.
    ///
    /// Missing parents are created. With `mode` the replacement is created at exactly that mode
    /// (never wider, not even briefly); without it an existing target's mode is carried over. On
    /// failure `path` is untouched and no swap file is left behind.
    fn write_atomic(&self, path: &Path, contents: &[u8], mode: Option<u32>) -> io::Result<()>;
    /// Create `path` and every missing parent with exactly `mode`, never wider, not even
    /// briefly: the mode is given to the creation, not applied afterwards. A `create_dir_all`
    /// followed by `set_mode` leaves a window in which the directory is listable at the process
    /// umask — for the owner-only socket and auth-storage directories, a window in which anyone
    /// can list them.
    fn create_dir_all_with_mode(&self, path: &Path, mode: u32) -> io::Result<()>;
    fn create_dir_all(&self, path: &Path) -> io::Result<()>;
    /// Make `link` a hard link to `original`, failing when `link` already exists: unlike
    /// `rename`, a link never silently replaces the winner of a first-boot race (two daemons
    /// generating a signing key against one data directory — the loser keeps the winner's key
    /// rather than publishing its own over it).
    fn hard_link(&self, original: &Path, link: &Path) -> io::Result<()>;
    /// Copy the file at `from` to `to`, creating `to` or truncating it. Fails when `from` is
    /// missing or is not a file. Parents are not created. On DiskFs this is `std::fs::copy`,
    /// so the copy carries the source's mode; MemFs mints the copy with the default file mode.
    fn copy(&self, from: &Path, to: &Path) -> io::Result<()>;
    fn remove_file(&self, path: &Path) -> io::Result<()>;
    /// Remove an empty directory, failing on a non-empty one: `remove_dir_all` would delete a
    /// directory the caller did not create (a failed bind's cleanup removing only what it made).
    fn remove_dir(&self, path: &Path) -> io::Result<()>;
    fn remove_dir_all(&self, path: &Path) -> io::Result<()>;
    fn rename(&self, from: &Path, to: &Path) -> io::Result<()>;
    /// Like [`Fs::metadata`], but following a final symlink: what `execve` does too, so a `PATH`
    /// lookup for an executable must see the target's file bits rather than the link's.
    fn metadata_follow(&self, path: &Path) -> io::Result<FsMetadata>;
    fn metadata(&self, path: &Path) -> io::Result<FsMetadata>;
    /// The entries of `path`, as full paths, sorted.
    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>>;
    fn set_mode(&self, path: &Path, mode: u32) -> io::Result<()>;
    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf>;

    fn exists(&self, path: &Path) -> bool {
        self.metadata(path).is_ok()
    }
}
