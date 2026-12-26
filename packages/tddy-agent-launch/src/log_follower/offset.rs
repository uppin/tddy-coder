use std::path::PathBuf;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
// TODO(bounds-sweep): the three duplicated `use tokio::io::AsyncReadExt as _;` lines the move's
// import pass wrote here (one per moved item) were removed by hand — none of the moved code reads
// a stream, and `clippy -D warnings` rejects the unused imports. Build fix after a move, not moved
// code.

/// How far a follower has delivered a file: kept in memory, or persisted to a file of this host so
/// a follower that replaces it reads on from the same byte. A persisted offset names the file it
/// counts (`<offset>\t<path>`): a follower of another file — a session whose conversation changed —
/// reads that one from its first byte.
///
/// Clones share the offset: the one in memory, and the file.
#[derive(Debug, Clone, Default)]
pub struct FollowOffset {
    in_memory: Arc<AtomicU64>,
    persisted: Option<Persisted>,
}

/// Where an offset is persisted, and the filesystem it is persisted through.
#[derive(Debug, Clone)]
struct Persisted {
    fs: Arc<dyn tddy_fs_contract::Fs>,
    path: PathBuf,
}

impl FollowOffset {
    /// An offset that starts at the file's first byte and lives as long as its follower.
    #[must_use]
    pub fn in_memory() -> Self {
        Self::default()
    }

    /// An offset persisted at `path` on the filesystem `fs`: read when a follower starts, written
    /// after each delivered line. A missing or unreadable file is the file's first byte.
    #[must_use]
    pub fn persisted_at_on(fs: Arc<dyn tddy_fs_contract::Fs>, path: PathBuf) -> Self {
        Self {
            in_memory: Arc::default(),
            persisted: Some(Persisted { fs, path }),
        }
    }

    /// The byte the next follower of `followed` starts at: the last delivered, persisted or not.
    pub fn load(&self, followed: &str) -> u64 {
        let Some(Persisted { fs, path }) = &self.persisted else {
            return self.in_memory.load(Ordering::SeqCst);
        };
        match fs.read_to_string(path) {
            Ok(text) => match text.trim_end_matches('\n').split_once('\t') {
                Some((offset, counted)) if counted == followed => match offset.parse() {
                    Ok(offset) => offset,
                    Err(_) => {
                        log::warn!(
                            "follow offset {}: {offset:?} is not a byte offset; reading from the start",
                            path.display()
                        );
                        0
                    }
                },
                Some((_, counted)) => {
                    log::info!(
                        "follow offset {} counted {counted}, not {followed}: reading from the start",
                        path.display()
                    );
                    0
                }
                None => {
                    log::warn!(
                        "follow offset {}: {text:?} is not a byte offset; reading from the start",
                        path.display()
                    );
                    0
                }
            },
            Err(error) if error.kind() == std::io::ErrorKind::NotFound => 0,
            Err(error) => {
                log::warn!(
                    "follow offset {}: {error}; reading from the start",
                    path.display()
                );
                0
            }
        }
    }

    /// Record that every byte of `followed` before `offset` has been delivered. A persisted offset
    /// that cannot be written is logged: the follower keeps delivering, and only its replacement is
    /// affected.
    pub fn save(&self, offset: u64, followed: &str) {
        self.in_memory.store(offset, Ordering::SeqCst);
        let Some(Persisted { fs, path }) = &self.persisted else {
            return;
        };
        if let Err(error) =
            write_atomically(&**fs, path, format!("{offset}\t{followed}").as_bytes())
        {
            log::warn!("follow offset {}: {error}", path.display());
        }
    }

    /// Forget the offset: the file it counted is gone, and a file created in its place is read from
    /// its first byte.
    pub fn forget(&self) {
        self.in_memory.store(0, Ordering::SeqCst);
        if let Some(Persisted { fs, path }) = &self.persisted {
            remove_if_present_on(&**fs, path, "follow offset");
        }
    }
}

/// Remove `path`, a file that may already be gone; any other failure is logged under `what`.
pub(crate) fn remove_if_present_on(
    fs: &dyn tddy_fs_contract::Fs,
    path: &std::path::Path,
    what: &str,
) {
    if let Err(error) = fs.remove_file(path) {
        if error.kind() != std::io::ErrorKind::NotFound {
            log::warn!("removing {what} {}: {error}", path.display());
        }
    }
}

fn write_atomically(
    fs: &dyn tddy_fs_contract::Fs,
    path: &std::path::Path,
    contents: &[u8],
) -> std::io::Result<()> {
    if let Some(parent) = path.parent() {
        fs.create_dir_all(parent)?;
    }
    let temporary = path.with_extension("offset.tmp");
    fs.write(&temporary, contents)?;
    fs.rename(&temporary, path)
}
