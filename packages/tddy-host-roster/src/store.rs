//! `host-roster.yaml` in a session's dir: its manual entries and removed ids. One writer per session
//! dir (the daemon holding the session); written atomically through the `tddy-fs` port.
//!
//! Launch scripts are not kept here: they belong to a host, not to a session, and live in the tddy
//! home's `hosts/launch-scripts.yaml` ([`crate::launch_script_store`]). The `launch_scripts` and
//! `worktree_scripts` keys an older version wrote into this file are carried through a rewrite
//! untouched (as [`RosterRecord::extra`]) and never read.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_host_roster_api::api::roster_values::RosterError;

use crate::model::RosterRecord;

/// The roster file's name in a session dir.
pub const ROSTER_FILE: &str = "host-roster.yaml";

/// Reads and writes `host-roster.yaml` files.
#[derive(Debug, Clone)]
pub struct HostRosterStore {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl HostRosterStore {
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }

    /// The roster file of the session dir `session_dir`.
    pub fn path_in(session_dir: &Path) -> PathBuf {
        session_dir.join(ROSTER_FILE)
    }

    /// The record in `session_dir`; an absent (or blank) file is an empty record.
    pub fn load(&self, session_dir: &Path) -> Result<RosterRecord, RosterError> {
        let path = Self::path_in(session_dir);
        let text = match self.fs.read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Ok(RosterRecord::default());
            }
            Err(err) => {
                return Err(RosterError::Store(format!(
                    "read {}: {err}",
                    path.display()
                )));
            }
        };
        if text.trim().is_empty() {
            return Ok(RosterRecord::default());
        }
        serde_yaml::from_str(&text)
            .map_err(|err| RosterError::Store(format!("parse {}: {err}", path.display())))
    }

    /// Change the record in `session_dir` and write it back.
    pub fn update(
        &self,
        session_dir: &Path,
        change: impl FnOnce(&mut RosterRecord),
    ) -> Result<RosterRecord, RosterError> {
        let path = Self::path_in(session_dir);
        let mut record = self.load(session_dir)?;
        change(&mut record);
        let text = serde_yaml::to_string(&record)
            .map_err(|err| RosterError::Store(format!("serialize {}: {err}", path.display())))?;
        self.fs
            .write_atomic(&path, text.as_bytes(), None)
            .map_err(|err| RosterError::Store(format!("write {}: {err}", path.display())))?;
        Ok(record)
    }
}
