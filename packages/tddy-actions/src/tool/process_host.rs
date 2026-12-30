//! [`ProcessToolHost`]: the daemon's own process as a [`ToolHost`].

use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_actions_contract::ToolHost;
use tddy_fs_contract::Fs;

/// The daemon process as a [`ToolHost`]: its environment, its `PATH`, and the filesystem its
/// caller hands it.
#[derive(Debug, Clone)]
pub struct ProcessToolHost {
    fs: Arc<dyn Fs>,
}

impl ProcessToolHost {
    /// The process's environment and `PATH`, answering file questions through `fs`.
    #[must_use]
    pub fn new(fs: Arc<dyn Fs>) -> Self {
        Self { fs }
    }
}

impl ToolHost for ProcessToolHost {
    fn env_var(&self, name: &str) -> Option<String> {
        std::env::var(name).ok().filter(|value| !value.is_empty())
    }

    /// Relative and empty `PATH` entries are dropped. They name the daemon's working directory, and
    /// no jail should be granted a binary from wherever the daemon happened to start.
    /// An unset `PATH` is an empty search, which refuses the tool — it never falls back to a grant.
    fn path_dirs(&self) -> Vec<PathBuf> {
        std::env::var_os("PATH")
            .map(|path| {
                std::env::split_paths(&path)
                    .filter(|dir| dir.is_absolute())
                    .collect()
            })
            .unwrap_or_default()
    }

    fn is_executable_file(&self, path: &Path) -> bool {
        is_executable(self.fs.as_ref(), path)
    }

    fn canonicalize(&self, path: &Path) -> std::io::Result<PathBuf> {
        self.fs.canonicalize(path)
    }
}

fn is_executable(fs: &dyn Fs, path: &Path) -> bool {
    // `metadata_follow`, as before: the question stays about the file itself. Off Unix the
    // port reports no mode, and the old answer there was simply that the file exists.
    fs.metadata_follow(path).is_ok_and(|meta| {
        meta.kind == tddy_fs_contract::FsKind::File
            && meta.mode.is_none_or(|mode| mode & 0o111 != 0)
    })
}
