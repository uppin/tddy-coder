//! [`HeadlessConversationFiles`] over an [`Fs`](tddy_fs_contract::Fs).

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_coding_subagent_api::api::headless::HeadlessConversationFiles;

use crate::headless_files::{
    claim_headless_conversation_dir_on, close_headless_conversation_on, record_written_files_on,
    sweep_headless_dirs_on, HEADLESS_DIR,
};

/// The headless conversation files on the filesystem it is given.
pub struct FsHeadlessConversationFiles {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl FsHeadlessConversationFiles {
    #[must_use]
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }
}

impl HeadlessConversationFiles for FsHeadlessConversationFiles {
    fn conversations_dir(&self, tddy_data_dir: &Path) -> PathBuf {
        tddy_data_dir.join(HEADLESS_DIR)
    }

    fn claim(&self, dir: &Path, daemon_instance_id: &str) -> io::Result<()> {
        claim_headless_conversation_dir_on(&*self.fs, dir, daemon_instance_id)
    }

    fn record_written(&self, dir: &Path, files: &[PathBuf]) -> io::Result<()> {
        record_written_files_on(&*self.fs, dir, files)
    }

    fn close(&self, tddy_data_dir: &Path, conversation_id: &str) -> io::Result<Vec<PathBuf>> {
        close_headless_conversation_on(&*self.fs, tddy_data_dir, conversation_id)
    }

    fn sweep(&self, tddy_data_dir: &Path, daemon_instance_id: &str) -> io::Result<Vec<String>> {
        sweep_headless_dirs_on(&*self.fs, tddy_data_dir, daemon_instance_id)
    }
}
