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
        let sha256 = crate::model::launch_script_sha256(body);
        // A put of the very body already installed leaves the record installed;
        // any other body clears it (#host-launch 2/5).
        let installed_sha256 = self
            .load(session_dir)
            .ok()
            .and_then(|record| {
                record
                    .launch_scripts
                    .iter()
                    .find(|set| set.host_id == host_id)
                    .and_then(|set| set.scripts.iter().find(|script| script.name == name))
                    .cloned()
            })
            .filter(|existing| existing.sha256 == sha256)
            .and_then(|existing| existing.installed_sha256);
        let stored = crate::model::HostLaunchScript {
            name: name.to_string(),
            body: body.to_string(),
            sha256,
            updated_unix_ms: now_unix_ms,
            installed_sha256,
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
    /// A host or name with nothing cached is refused, and nothing is written.
    pub fn record_installed_launch_script(
        &self,
        session_dir: &Path,
        host_id: &str,
        name: &str,
        sha256: &str,
    ) -> Result<(), RosterError> {
        let cached = self
            .load(session_dir)?
            .launch_scripts
            .iter()
            .find(|set| set.host_id == host_id)
            .and_then(|set| set.scripts.iter().find(|script| script.name == name))
            .is_some();
        if !cached {
            return Err(RosterError::Store(format!(
                "no cached launch script {name:?} for host {host_id}"
            )));
        }
        self.update(session_dir, |record| {
            let script = record
                .launch_scripts
                .iter_mut()
                .find(|set| set.host_id == host_id)
                .and_then(|set| set.scripts.iter_mut().find(|script| script.name == name));
            if let Some(script) = script {
                script.installed_sha256 = Some(sha256.to_string());
            }
        })?;
        Ok(())
    }

    /// Put `body` as the worktree launch script `name` cached for `host_id` and the
    /// repository `repo_key`, replacing any script of that name (#host-launch 5/5).
    /// A worktree set carries no installed hash of its own: the host scope's
    /// `record_installed_launch_script` never touches it, so the install record
    /// stays host-scope only and a put always records a fresh script.
    pub fn put_worktree_launch_script(
        &self,
        session_dir: &Path,
        host_id: &str,
        repo_key: &str,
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
            installed_sha256: None,
        };
        self.update(session_dir, |record| {
            match record
                .worktree_scripts
                .iter_mut()
                .find(|set| set.host_id == host_id && set.repo_key == repo_key)
            {
                Some(set) => match set.scripts.iter_mut().find(|s| s.name == name) {
                    Some(existing) => *existing = stored.clone(),
                    None => set.scripts.push(stored.clone()),
                },
                None => record
                    .worktree_scripts
                    .push(crate::model::WorktreeLaunchScriptSet {
                        host_id: host_id.to_string(),
                        repo_key: repo_key.to_string(),
                        scripts: vec![stored.clone()],
                    }),
            }
        })?;
        Ok(stored)
    }

    /// The worktree launch scripts cached for `host_id` and `repo_key`; an empty set
    /// when none were put.
    pub fn worktree_launch_scripts(
        &self,
        session_dir: &Path,
        host_id: &str,
        repo_key: &str,
    ) -> Result<crate::model::WorktreeLaunchScriptSet, RosterError> {
        let record = self.load(session_dir)?;
        Ok(record
            .worktree_scripts
            .iter()
            .find(|set| set.host_id == host_id && set.repo_key == repo_key)
            .cloned()
            .unwrap_or(crate::model::WorktreeLaunchScriptSet {
                host_id: host_id.to_string(),
                repo_key: repo_key.to_string(),
                scripts: Vec::new(),
            }))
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
