//! `host-roster.yaml` in a session's dir: its manual entries and removed ids. One writer per session
//! dir (the daemon holding the session); written atomically through the `tddy-fs` port.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use crate::model::{RosterError, RosterRecord};

/// The roster file's name in a session dir.
pub const ROSTER_FILE: &str = "host-roster.yaml";

/// Reads and writes `host-roster.yaml` files.
#[derive(Debug, Clone)]
pub struct HostRosterStore {
    fs: Arc<dyn tddy_fs::Fs>,
}

impl HostRosterStore {
    pub fn new(fs: Arc<dyn tddy_fs::Fs>) -> Self {
        Self { fs }
    }

    /// The roster file of the session dir `session_dir`.
    pub fn path_in(session_dir: &Path) -> PathBuf {
        session_dir.join(ROSTER_FILE)
    }

    /// The record in `session_dir`; an absent file is an empty record.
    pub fn load(&self, session_dir: &Path) -> Result<RosterRecord, RosterError> {
        let _ = (&self.fs, session_dir);
        todo!("TODO(host-roster): implement")
    }

    /// Change the record in `session_dir` and write it back.
    pub fn update(
        &self,
        session_dir: &Path,
        change: impl FnOnce(&mut RosterRecord),
    ) -> Result<RosterRecord, RosterError> {
        let _ = (session_dir, change);
        todo!("TODO(host-roster): implement")
    }
}
