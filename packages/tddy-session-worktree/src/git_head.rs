//! The [`HeadReader`] over the filesystem.
//!
//! The reading itself is the `tddy-session-worktree-head` library, which the daemon's crates name
//! directly.
//!
//! Product contract: `docs/ft/daemon/session-worktree-sync.md` AC1.

use std::path::Path;
use std::sync::Arc;

use tddy_session_worktree_api::api::head::HeadReader;
pub use tddy_session_worktree_head::read_head_commit_on;

/// The [`HeadReader`] that reads HEAD from the filesystem.
pub struct FsHeadReader {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl FsHeadReader {
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

impl HeadReader for FsHeadReader {
    fn read_head_commit(&self, worktree_root: &Path) -> String {
        read_head_commit_on(&*self.fs, worktree_root)
    }
}
