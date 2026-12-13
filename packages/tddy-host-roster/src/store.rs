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
        session_dir: &Path,
        host_id: &str,
        name: &str,
        body: &str,
        now_unix_ms: u64,
    ) -> Result<crate::model::HostLaunchScript, RosterError> {
        check_script_name(name)?;
        let stored = crate::model::HostLaunchScript {
            name: name.to_string(),
            body: body.to_string(),
            sha256: crate::model::launch_script_sha256(body),
            updated_unix_ms: now_unix_ms,
        };
        self.update(session_dir, |record| {
            match record
                .launch_scripts
                .iter_mut()
                .find(|set| set.host_id == host_id)
            {
                Some(set) => match set.scripts.iter_mut().find(|s| s.name == name) {
                    Some(existing) => *existing = stored.clone(),
                    None => set.scripts.push(stored.clone()),
                },
                None => record
                    .launch_scripts
                    .push(crate::model::HostLaunchScriptSet {
                        host_id: host_id.to_string(),
                        scripts: vec![stored.clone()],
                    }),
            }
        })?;
        Ok(stored)
    }

    /// The launch scripts cached for `host_id`; an empty set when none were put.
    pub fn launch_scripts(
        &self,
        session_dir: &Path,
        host_id: &str,
    ) -> Result<crate::model::HostLaunchScriptSet, RosterError> {
        let record = self.load(session_dir)?;
        Ok(record
            .launch_scripts
            .iter()
            .find(|set| set.host_id == host_id)
            .cloned()
            .unwrap_or(crate::model::HostLaunchScriptSet {
                host_id: host_id.to_string(),
                scripts: Vec::new(),
            }))
    }

    /// Record that the script `name` cached for `host_id` is installed on the host with
    /// hash `sha256` (#host-launch 2/5). Putting a new body for that name clears it.
    pub fn record_installed_launch_script(
        &self,
        _session_dir: &Path,
        _host_id: &str,
        _name: &str,
        _sha256: &str,
    ) -> Result<(), RosterError> {
        todo!("n2: implement record_installed_launch_script")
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

/// A launch script name is a plain file name on the target: non-empty, no
/// directory separator, no parent reference — never a path.
fn check_script_name(name: &str) -> Result<(), RosterError> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(RosterError::Store(format!(
            "launch script name must be a plain file name, not {name:?}"
        )));
    }
    Ok(())
}
