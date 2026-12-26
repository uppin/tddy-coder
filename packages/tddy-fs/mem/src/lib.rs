//! The in-memory adapter of the filesystem port.
//!
//! `tddy-fs` re-exports [`MemFs`] as `tddy_fs::MemFs`, and `tddy-fs-testing` as its own, so a test of a
//! module that may not depend on `tddy-fs` drives the same filesystem.

mod tree;

use std::io;
use std::path::{Path, PathBuf};
use std::sync::{Mutex, MutexGuard};
use std::time::SystemTime;

use crate::tree::ensure_dir;
use crate::tree::ensure_dir_with_mode;
use crate::tree::is_a_directory;
use crate::tree::normalized;
use crate::tree::not_a_directory;
use crate::tree::not_found;
use crate::tree::require_parent_dirs;
use crate::tree::socket_not_storage;
use crate::tree::take_fault;
use crate::tree::Node;
use crate::tree::Tree;
use crate::tree::DEFAULT_FILE_MODE;
use tddy_fs_contract::{Fs, FsMetadata};

/// [`Fs`] over an in-memory tree: files, directories and modes, with the same atomic-write
/// guarantees as `tddy_fs::DiskFs`, and fault injection for the failure paths a real disk only
/// shows when it is full.
///
/// The tree has no passwd: every node is owned by uid 0 unless a test says otherwise with
/// [`MemFs::set_uid`]. Socket files exist so ownership and replacement checks can run against
/// the tree; they are created with [`MemFs::create_socket`] and refuse reads and writes, as
/// opening a socket for I/O fails on disk.
///
/// Paths are resolved lexically: without symlinks there is nothing else `..` could mean, and a
/// missing path is [`io::ErrorKind::NotFound`] wherever the real disk would say `ENOENT`. Error
/// kinds otherwise mirror what the same call returns on Linux (`IsADirectory` for reading a
/// directory, `NotADirectory` for a file in place of a directory, and so on), so a test that
/// asserts on a kind holds against either adapter.
#[derive(Debug, Default)]
pub struct MemFs {
    tree: Mutex<Tree>,
    /// Bytes handed out by every read, so a test can tell an incremental reader from one that
    /// re-reads a whole file.
    bytes_read: std::sync::atomic::AtomicU64,
}

impl MemFs {
    #[must_use]
    pub fn new() -> Self {
        Self::default()
    }

    /// The bytes every read of this filesystem has returned so far.
    #[must_use]
    pub fn bytes_read(&self) -> u64 {
        self.bytes_read.load(std::sync::atomic::Ordering::Relaxed)
    }

    fn lock(&self) -> MutexGuard<'_, Tree> {
        // A poisoned lock means an earlier caller panicked mid-operation; the tree it guards is
        // whole (every mutation completes before the lock is released), so there is no torn
        // state to inherit.
        self.tree
            .lock()
            .unwrap_or_else(|poisoned| poisoned.into_inner())
    }
}

impl Fs for MemFs {
    fn read(&self, path: &Path) -> io::Result<Vec<u8>> {
        let key = normalized(path)?;
        match self.lock().nodes.get(&key) {
            Some(Node::File { bytes, .. }) => {
                self.bytes_read
                    .fetch_add(bytes.len() as u64, std::sync::atomic::Ordering::Relaxed);
                Ok(bytes.clone())
            }
            Some(Node::Dir { .. }) => Err(is_a_directory(path)),
            Some(Node::Socket { .. }) => Err(socket_not_storage(path)),
            None => Err(not_found(path)),
        }
    }

    fn read_from(&self, path: &Path, offset: u64) -> io::Result<Vec<u8>> {
        let key = normalized(path)?;
        match self.lock().nodes.get(&key) {
            Some(Node::File { bytes, .. }) => {
                let start = usize::try_from(offset)
                    .unwrap_or(usize::MAX)
                    .min(bytes.len());
                let slice = bytes[start..].to_vec();
                self.bytes_read
                    .fetch_add(slice.len() as u64, std::sync::atomic::Ordering::Relaxed);
                Ok(slice)
            }
            Some(Node::Dir { .. }) => Err(is_a_directory(path)),
            Some(Node::Socket { .. }) => Err(socket_not_storage(path)),
            None => Err(not_found(path)),
        }
    }

    fn read_to_string(&self, path: &Path) -> io::Result<String> {
        let bytes = self.read(path)?;
        String::from_utf8(bytes).map_err(|e| io::Error::new(io::ErrorKind::InvalidData, e))
    }

    fn write(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        require_parent_dirs(&tree, &key)?;
        if matches!(tree.nodes.get(&key), Some(Node::Dir { .. })) {
            return Err(is_a_directory(path));
        }
        if matches!(tree.nodes.get(&key), Some(Node::Socket { .. })) {
            return Err(socket_not_storage(path));
        }
        take_fault(&mut tree, path)?;
        // A truncated file keeps its identity, owner and mode, as on disk; a new file is
        // minted and owned by the tree's default owner.
        let kept = tree.nodes.get(&key).and_then(|node| match node {
            Node::File { id, uid, .. } => Some((*id, *uid)),
            Node::Dir { .. } | Node::Socket { .. } => None,
        });
        let (id, uid) = kept.unwrap_or_else(|| (tree.mint(), 0));
        let mode = match tree.nodes.get(&key) {
            Some(Node::File { mode, .. }) => *mode,
            _ => DEFAULT_FILE_MODE,
        };
        tree.nodes
            .insert(key, Node::file(id, uid, contents.to_vec(), mode));
        Ok(())
    }

    fn create_new(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        if tree.nodes.contains_key(&key) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{}: already exists", path.display()),
            ));
        }
        require_parent_dirs(&tree, &key)?;
        take_fault(&mut tree, path)?;
        // A new file is minted and owned by the tree's default owner, as in [`Fs::write`].
        let (id, uid) = (tree.mint(), 0);
        tree.nodes.insert(
            key,
            Node::file(id, uid, contents.to_vec(), DEFAULT_FILE_MODE),
        );
        Ok(())
    }

    fn create_new_with_mode(&self, path: &Path, contents: &[u8], mode: u32) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        if tree.nodes.contains_key(&key) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{}: already exists", path.display()),
            ));
        }
        require_parent_dirs(&tree, &key)?;
        take_fault(&mut tree, path)?;
        let (id, uid) = (tree.mint(), 0);
        tree.nodes
            .insert(key, Node::file(id, uid, contents.to_vec(), mode));
        Ok(())
    }

    fn append(&self, path: &Path, contents: &[u8]) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        require_parent_dirs(&tree, &key)?;
        if matches!(tree.nodes.get(&key), Some(Node::Dir { .. })) {
            return Err(is_a_directory(path));
        }
        if matches!(tree.nodes.get(&key), Some(Node::Socket { .. })) {
            return Err(socket_not_storage(path));
        }
        take_fault(&mut tree, path)?;
        match tree.nodes.get_mut(&key) {
            Some(Node::File {
                bytes, modified, ..
            }) => {
                bytes.extend_from_slice(contents);
                *modified = SystemTime::now();
            }
            Some(Node::Dir { .. } | Node::Socket { .. }) => {
                unreachable!("directory and socket checked above")
            }
            None => {
                let id = tree.mint();
                tree.nodes
                    .insert(key, Node::file(id, 0, contents.to_vec(), DEFAULT_FILE_MODE));
            }
        }
        Ok(())
    }

    fn write_atomic(&self, path: &Path, contents: &[u8], mode: Option<u32>) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        if let Some(parent) = key.parent() {
            if !parent.as_os_str().is_empty() {
                ensure_dir(&mut tree, parent)?;
            }
        }
        if matches!(tree.nodes.get(&key), Some(Node::Dir { .. })) {
            // The disk fails here too: `rename` refuses to replace a directory with a file.
            return Err(is_a_directory(path));
        }
        if matches!(tree.nodes.get(&key), Some(Node::Socket { .. })) {
            return Err(socket_not_storage(path));
        }
        take_fault(&mut tree, path)?;
        // The swap file never enters the tree: it is built aside and committed whole, so a
        // failure — here or anywhere above — leaves the old contents and no swap behind. The
        // commit replaces the node, so the replacement carries a new identity — as the
        // rename on disk gives it a new inode — while mode and owner carry over.
        let (mode, uid) = match (mode, tree.nodes.get(&key)) {
            (Some(mode), _) => (mode, tree.nodes.get(&key).map(Node::uid).unwrap_or(0)),
            (None, Some(Node::File { mode, uid, .. })) => (*mode, *uid),
            (None, _) => (DEFAULT_FILE_MODE, 0),
        };
        let id = tree.mint();
        tree.nodes
            .insert(key, Node::file(id, uid, contents.to_vec(), mode));
        Ok(())
    }

    fn create_dir_all_with_mode(&self, path: &Path, mode: u32) -> io::Result<()> {
        let key = normalized(path)?;
        ensure_dir_with_mode(&mut self.lock(), &key, mode)
    }

    fn create_dir_all(&self, path: &Path) -> io::Result<()> {
        let key = normalized(path)?;
        ensure_dir(&mut self.lock(), &key)
    }

    fn hard_link(&self, original: &Path, link: &Path) -> io::Result<()> {
        let src = normalized(original)?;
        let dst = normalized(link)?;
        let mut tree = self.lock();
        let node = tree
            .nodes
            .get(&src)
            .ok_or_else(|| not_found(original))?
            .clone();
        // Directories cannot be hard-linked on disk either.
        if matches!(node, Node::Dir { .. }) {
            return Err(io::Error::new(
                io::ErrorKind::PermissionDenied,
                format!("{}: is a directory", original.display()),
            ));
        }
        require_parent_dirs(&tree, &dst)?;
        if tree.nodes.contains_key(&dst) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{}: already exists", link.display()),
            ));
        }
        // The same node under two names: one identity, as one inode on disk.
        tree.nodes.insert(dst, node);
        Ok(())
    }

    fn copy(&self, from: &Path, to: &Path) -> io::Result<()> {
        let src = normalized(from)?;
        let dst = normalized(to)?;
        let mut tree = self.lock();
        let bytes = match tree.nodes.get(&src) {
            Some(Node::File { bytes, .. }) => bytes.clone(),
            Some(Node::Dir { .. }) => return Err(is_a_directory(from)),
            Some(Node::Socket { .. }) => return Err(socket_not_storage(from)),
            None => return Err(not_found(from)),
        };
        require_parent_dirs(&tree, &dst)?;
        // A copy is a new file with the source's bytes, as on disk.
        let (id, uid) = (tree.mint(), 0);
        tree.nodes
            .insert(dst, Node::file(id, uid, bytes, DEFAULT_FILE_MODE));
        Ok(())
    }

    fn remove_file(&self, path: &Path) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        match tree.nodes.get(&key) {
            Some(Node::Dir { .. }) => Err(is_a_directory(path)),
            Some(Node::File { .. } | Node::Socket { .. }) => {
                tree.nodes.remove(&key);
                Ok(())
            }
            None => Err(not_found(path)),
        }
    }

    fn remove_dir(&self, path: &Path) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        match tree.nodes.get(&key) {
            None => Err(not_found(path)),
            Some(Node::File { .. } | Node::Socket { .. }) => Err(not_a_directory(path)),
            Some(Node::Dir { .. }) => {
                if key == Path::new("/") {
                    return Err(io::Error::new(
                        io::ErrorKind::InvalidInput,
                        "cannot remove the filesystem root",
                    ));
                }
                let empty = !tree.nodes.keys().any(|p| p.parent() == Some(key.as_path()));
                if !empty {
                    return Err(io::Error::new(
                        io::ErrorKind::DirectoryNotEmpty,
                        format!("{}: directory not empty", path.display()),
                    ));
                }
                tree.nodes.remove(&key);
                Ok(())
            }
        }
    }

    fn remove_dir_all(&self, path: &Path) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        match tree.nodes.get(&key) {
            None => Err(not_found(path)),
            Some(Node::File { .. } | Node::Socket { .. }) => Err(not_a_directory(path)),
            Some(Node::Dir { .. }) => {
                if key == Path::new("/") {
                    // The root itself is never removed; its whole subtree is.
                    tree.nodes.retain(|p, _| *p == key);
                } else {
                    tree.nodes.retain(|p, _| *p != key && !p.starts_with(&key));
                }
                Ok(())
            }
        }
    }

    fn rename(&self, from: &Path, to: &Path) -> io::Result<()> {
        let old = normalized(from)?;
        let new = normalized(to)?;
        if old == Path::new("/") {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                "cannot rename the filesystem root",
            ));
        }
        let mut tree = self.lock();
        let old_node = tree.nodes.get(&old).ok_or_else(|| not_found(from))?.clone();
        if old == new {
            return Ok(());
        }
        if new.starts_with(&old) {
            return Err(io::Error::new(
                io::ErrorKind::InvalidInput,
                format!("{}: cannot move a directory into itself", to.display()),
            ));
        }
        require_parent_dirs(&tree, &new)?;
        match tree.nodes.get(&new) {
            Some(Node::Dir { .. })
                if matches!(old_node, Node::File { .. } | Node::Socket { .. }) =>
            {
                return Err(is_a_directory(to));
            }
            Some(Node::File { .. } | Node::Socket { .. })
                if matches!(old_node, Node::Dir { .. }) =>
            {
                return Err(not_a_directory(to));
            }
            Some(Node::Dir { .. }) => {
                let empty = !tree.nodes.keys().any(|p| p != &new && p.starts_with(&new));
                if !empty {
                    return Err(io::Error::new(
                        io::ErrorKind::DirectoryNotEmpty,
                        format!("{}: directory not empty", to.display()),
                    ));
                }
                tree.nodes.remove(&new);
            }
            Some(Node::File { .. } | Node::Socket { .. }) => {
                tree.nodes.remove(&new);
            }
            None => {}
        }
        if matches!(old_node, Node::Dir { .. }) {
            let moved: Vec<(PathBuf, Node)> = tree
                .nodes
                .iter()
                .filter(|(p, _)| *p != &old && p.starts_with(&old))
                .map(|(p, node)| {
                    let rest = p.strip_prefix(&old).expect("filtered by prefix");
                    (new.join(rest), node.clone())
                })
                .collect();
            tree.nodes.retain(|p, _| *p != old && !p.starts_with(&old));
            tree.nodes.extend(moved);
        } else {
            tree.nodes.remove(&old);
        }
        tree.nodes.insert(new, old_node);
        Ok(())
    }

    fn metadata_follow(&self, path: &Path) -> io::Result<FsMetadata> {
        // The tree holds no symlinks, so following resolves exactly like not following.
        self.metadata(path)
    }

    fn metadata(&self, path: &Path) -> io::Result<FsMetadata> {
        let key = normalized(path)?;
        self.lock()
            .nodes
            .get(&key)
            .map(Node::metadata)
            .ok_or_else(|| not_found(path))
    }

    fn read_dir(&self, path: &Path) -> io::Result<Vec<PathBuf>> {
        let key = normalized(path)?;
        let tree = self.lock();
        match tree.nodes.get(&key) {
            None => Err(not_found(path)),
            Some(Node::File { .. } | Node::Socket { .. }) => Err(not_a_directory(path)),
            Some(Node::Dir { .. }) => Ok(tree
                .nodes
                .keys()
                .filter(|p| p.parent() == Some(key.as_path()))
                .cloned()
                .collect()),
        }
    }

    fn set_mode(&self, path: &Path, mode: u32) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        match tree.nodes.get_mut(&key) {
            Some(
                Node::File { mode: slot, .. }
                | Node::Dir { mode: slot, .. }
                | Node::Socket { mode: slot, .. },
            ) => {
                *slot = mode;
                Ok(())
            }
            None => Err(not_found(path)),
        }
    }

    fn canonicalize(&self, path: &Path) -> io::Result<PathBuf> {
        let key = normalized(path)?;
        if self.lock().nodes.contains_key(&key) {
            Ok(key)
        } else {
            Err(not_found(path))
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// `read_from` returns the bytes from the offset to the end, reads nothing past the end,
    /// and counts only the slice it handed out in `bytes_read`.
    #[test]
    fn read_from_reads_from_the_offset_to_the_end() {
        let fs = MemFs::new();
        let path = Path::new("/log.txt");
        fs.write(path, b"hello world").unwrap();

        assert_eq!(fs.read_from(path, 0).unwrap(), b"hello world");
        assert_eq!(fs.read_from(path, 6).unwrap(), b"world");
        assert_eq!(fs.read_from(path, 11).unwrap(), b"");
        assert_eq!(fs.read_from(path, 100).unwrap(), b"");
        assert_eq!(fs.bytes_read(), 16);
    }

    /// A missing file fails the way `read` fails.
    #[test]
    fn read_from_a_missing_file_is_not_found() {
        let fs = MemFs::new();

        let err = fs.read_from(Path::new("/missing"), 0).unwrap_err();

        assert_eq!(err.kind(), io::ErrorKind::NotFound);
    }
}
