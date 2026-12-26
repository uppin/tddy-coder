use crate::MemFs;
use std::collections::BTreeMap;
use std::io;
use std::path::Component;
use std::path::Path;
use std::path::PathBuf;
use std::time::SystemTime;
use tddy_fs_contract::{FsKind, FsMetadata};

/// What a new file carries when no mode was stated, as under a `0o022` umask.
pub(super) const DEFAULT_FILE_MODE: u32 = 0o644;
/// What a new directory carries when created, as under a `0o022` umask.
pub(super) const DEFAULT_DIR_MODE: u32 = 0o755;
/// What a new socket carries: a bound socket is born `0o777` masked by the umask.
pub(super) const DEFAULT_SOCKET_MODE: u32 = 0o755;

#[derive(Debug, Clone)]
pub(super) enum Node {
    File {
        id: u64,
        uid: u32,
        bytes: Vec<u8>,
        mode: u32,
        modified: SystemTime,
    },
    Dir {
        id: u64,
        uid: u32,
        mode: u32,
        modified: SystemTime,
    },
    Socket {
        id: u64,
        uid: u32,
        mode: u32,
        modified: SystemTime,
    },
}

impl Node {
    fn kind(&self) -> FsKind {
        match self {
            Node::File { .. } => FsKind::File,
            Node::Dir { .. } => FsKind::Dir,
            Node::Socket { .. } => FsKind::Socket,
        }
    }

    fn id(&self) -> u64 {
        match self {
            Node::File { id, .. } | Node::Dir { id, .. } | Node::Socket { id, .. } => *id,
        }
    }

    pub(super) fn uid(&self) -> u32 {
        match self {
            Node::File { uid, .. } | Node::Dir { uid, .. } | Node::Socket { uid, .. } => *uid,
        }
    }

    fn mode(&self) -> u32 {
        match self {
            Node::File { mode, .. } | Node::Dir { mode, .. } | Node::Socket { mode, .. } => *mode,
        }
    }

    fn modified(&self) -> SystemTime {
        match self {
            Node::File { modified, .. }
            | Node::Dir { modified, .. }
            | Node::Socket { modified, .. } => *modified,
        }
    }

    pub(super) fn metadata(&self) -> FsMetadata {
        FsMetadata {
            kind: self.kind(),
            len: match self {
                Node::File { bytes, .. } => bytes.len() as u64,
                // A real directory reports its allocated size, a socket nothing to read;
                // both meaningless here, so zero.
                Node::Dir { .. } | Node::Socket { .. } => 0,
            },
            mode: Some(self.mode() & 0o7777),
            modified: Some(self.modified()),
            uid: Some(self.uid()),
            // One tree, one device; `id` is the tree's own inode number. A rename keeps the
            // node and its identity; a replacement mints a new one — as on disk.
            dev: Some(0),
            ino: Some(self.id()),
        }
    }
}

#[derive(Debug)]
pub(super) struct Tree {
    pub(super) nodes: BTreeMap<PathBuf, Node>,
    /// The next inode number the tree hands out.
    next_id: u64,
    /// A write failure waiting for the next bytes that reach the tree.
    pub(super) fault: Option<io::ErrorKind>,
}

impl Default for Tree {
    fn default() -> Self {
        // The root always exists, as on a real filesystem.
        let mut tree = Self {
            nodes: BTreeMap::new(),
            next_id: 1,
            fault: None,
        };
        let root = Node::Dir {
            id: tree.mint(),
            uid: 0,
            mode: DEFAULT_DIR_MODE,
            modified: SystemTime::now(),
        };
        tree.nodes.insert(PathBuf::from("/"), root);
        tree
    }
}

impl Tree {
    pub(super) fn mint(&mut self) -> u64 {
        let id = self.next_id;
        self.next_id += 1;
        id
    }
}

impl Node {
    pub(super) fn file(id: u64, uid: u32, bytes: Vec<u8>, mode: u32) -> Self {
        Node::File {
            id,
            uid,
            bytes,
            mode,
            modified: SystemTime::now(),
        }
    }
}

/// Resolve `path` to the key the tree holds it under: `.` dropped, `..` applied, clamped at the
/// root. The empty path names nothing, so it is [`io::ErrorKind::NotFound`] everywhere.
pub(super) fn normalized(path: &Path) -> io::Result<PathBuf> {
    let mut out = PathBuf::new();
    for component in path.components() {
        match component {
            Component::Prefix(prefix) => out.push(prefix.as_os_str()),
            Component::RootDir => out.push(Component::RootDir),
            Component::CurDir => {}
            Component::ParentDir => {
                if !out.pop() {
                    // Nothing left to pop: above the start of a relative path, where `..` stays.
                    // (`pop` on a root leaves the root, so an absolute path clamps there.)
                    out.push("..");
                }
            }
            Component::Normal(part) => out.push(part),
        }
    }
    if out.as_os_str().is_empty() {
        Err(io::Error::new(
            io::ErrorKind::NotFound,
            format!("{}: no such file or directory", path.display()),
        ))
    } else {
        Ok(out)
    }
}

/// Fail the write when a fault is armed, consuming it.
pub(super) fn take_fault(tree: &mut Tree, path: &Path) -> io::Result<()> {
    if let Some(kind) = tree.fault.take() {
        return Err(io::Error::new(
            kind,
            format!("{}: injected write failure", path.display()),
        ));
    }
    Ok(())
}

/// Create `dir` and every ancestor it needs, as [`std::fs::create_dir_all`]: a missing level is
/// created at `mode`, a file or socket in the way of an intermediate level is `NotADirectory`,
/// and the final level itself being a file is `AlreadyExists`. An existing directory keeps the
/// mode it carries — as [`Fs::create_dir_all_with_mode`] on disk.
pub(super) fn ensure_dir_with_mode(tree: &mut Tree, dir: &Path, mode: u32) -> io::Result<()> {
    let levels: Vec<PathBuf> = dir.ancestors().map(Path::to_path_buf).collect();
    for level in levels.iter().rev() {
        if level.as_os_str().is_empty() {
            continue;
        }
        match tree.nodes.get(level) {
            None => {
                let id = tree.mint();
                tree.nodes.insert(
                    level.clone(),
                    Node::Dir {
                        id,
                        uid: 0,
                        mode,
                        modified: SystemTime::now(),
                    },
                );
            }
            Some(Node::Dir { .. }) => {}
            Some(Node::File { .. } | Node::Socket { .. }) => {
                let kind = if level == dir {
                    io::ErrorKind::AlreadyExists
                } else {
                    io::ErrorKind::NotADirectory
                };
                return Err(io::Error::new(
                    kind,
                    format!("{}: not a directory", level.display()),
                ));
            }
        }
    }
    Ok(())
}

/// Create `dir` and every ancestor it needs at the default directory mode.
pub(super) fn ensure_dir(tree: &mut Tree, dir: &Path) -> io::Result<()> {
    ensure_dir_with_mode(tree, dir, DEFAULT_DIR_MODE)
}

/// The parent chain `path` needs must already exist as directories: a missing level is `NotFound`,
/// a file in the way is `NotADirectory`. The empty parent of a bare filename needs nothing.
pub(super) fn require_parent_dirs(tree: &Tree, path: &Path) -> io::Result<()> {
    let Some(parent) = path.parent() else {
        return Ok(());
    };
    if parent.as_os_str().is_empty() {
        return Ok(());
    }
    for level in parent.ancestors() {
        if level.as_os_str().is_empty() {
            continue;
        }
        match tree.nodes.get(level) {
            Some(Node::Dir { .. }) => {}
            Some(Node::File { .. } | Node::Socket { .. }) => {
                return Err(io::Error::new(
                    io::ErrorKind::NotADirectory,
                    format!("{}: not a directory", level.display()),
                ));
            }
            None => {
                return Err(io::Error::new(
                    io::ErrorKind::NotFound,
                    format!("{}: no such file or directory", level.display()),
                ));
            }
        }
    }
    Ok(())
}

pub(super) fn not_found(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotFound,
        format!("{}: no such file or directory", path.display()),
    )
}

pub(super) fn is_a_directory(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::IsADirectory,
        format!("{}: is a directory", path.display()),
    )
}

pub(super) fn not_a_directory(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::NotADirectory,
        format!("{}: not a directory", path.display()),
    )
}

/// A socket is an endpoint, not storage: opening one for bytes fails on disk too.
pub(super) fn socket_not_storage(path: &Path) -> io::Error {
    io::Error::new(
        io::ErrorKind::InvalidInput,
        format!("{}: is a socket, not a file", path.display()),
    )
}

impl MemFs {
    /// Make the next write that reaches the tree fail with `kind` part-way through — after some
    /// bytes of the new contents are written, as `ENOSPC` does.
    ///
    /// The failure consumes the fault: one armed fault fails exactly one write. A faulted write
    /// leaves the tree unchanged — the old contents, if any, stay whole, and no swap file appears
    /// — however the bytes would have landed. Arming a second fault replaces the first.
    pub fn fail_next_write(&self, kind: io::ErrorKind) {
        self.lock().fault = Some(kind);
    }

    /// Every path the tree holds, files and directories, sorted.
    #[must_use]
    pub fn paths(&self) -> Vec<PathBuf> {
        self.lock().nodes.keys().cloned().collect()
    }

    /// Say `path` is owned by `uid`: the ownership a test needs its guard to see.
    pub fn set_uid(&self, path: &Path, uid: u32) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        match tree.nodes.get_mut(&key) {
            Some(
                Node::File { uid: slot, .. }
                | Node::Dir { uid: slot, .. }
                | Node::Socket { uid: slot, .. },
            ) => {
                *slot = uid;
                Ok(())
            }
            None => Err(not_found(path)),
        }
    }

    /// Record a bound socket at `path`: what a test needs before it can check that a stale
    /// socket is cleared — or kept, when something listens or the owner differs. The parent
    /// must exist, as `bind` fails without it.
    pub fn create_socket(&self, path: &Path) -> io::Result<()> {
        let key = normalized(path)?;
        let mut tree = self.lock();
        require_parent_dirs(&tree, &key)?;
        if tree.nodes.contains_key(&key) {
            return Err(io::Error::new(
                io::ErrorKind::AlreadyExists,
                format!("{}: already exists", path.display()),
            ));
        }
        let id = tree.mint();
        tree.nodes.insert(
            key,
            Node::Socket {
                id,
                uid: 0,
                mode: DEFAULT_SOCKET_MODE,
                modified: SystemTime::now(),
            },
        );
        Ok(())
    }
}
