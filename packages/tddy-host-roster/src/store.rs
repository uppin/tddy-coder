//! `host-roster.yaml` in a session's dir: its manual entries and removed ids. One writer per session
//! dir (the daemon holding the session); written atomically through the `tddy-fs` port.

use std::io;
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

    /// Put `body` as the launch script `name` cached for `host_id`, replacing any script
    /// of that name, and return the stored script with its hash (#host-launch 1/5).
    pub fn put_launch_script(
        &self,
        _session_dir: &Path,
        _host_id: &str,
        _name: &str,
        _body: &str,
        _now_unix_ms: u64,
    ) -> Result<crate::model::HostLaunchScript, RosterError> {
        todo!("n1: implement put_launch_script")
    }

    /// The launch scripts cached for `host_id`; an empty set when none were put.
    pub fn launch_scripts(
        &self,
        _session_dir: &Path,
        _host_id: &str,
    ) -> Result<crate::model::HostLaunchScriptSet, RosterError> {
        todo!("n1: implement launch_scripts")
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
