//! `<tddy home>/hosts/launch-scripts.yaml`: the launch scripts cached for each host, and for each
//! host and repository, in one file per OS user's tddy home (#host-launch, host-level store).
//!
//! A launch script belongs to a host, not to a session: whichever session put or installed it,
//! every start, resume and roster read of that host finds the one copy here. The per-session
//! `host-roster.yaml` keeps only a session's manual entries and removed ids; launch scripts an
//! older version left there are carried through its rewrites untouched and never read.
//!
//! One writer per tddy home (the daemon holding its sessions); written atomically through the
//! `tddy-fs` port.

use std::io;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_host_roster_api::api::launch_scripts::{
    CachedLaunchScripts, HostLaunchScript, HostLaunchScriptSet, WorktreeLaunchScriptSet,
};
use tddy_host_roster_api::api::roster_values::RosterError;
use tddy_host_roster_scripts::launch_script_sha256;

/// The launch scripts file, relative to a tddy home (the directory holding `sessions/`).
pub const LAUNCH_SCRIPTS_FILE: &str = "hosts/launch-scripts.yaml";

/// `launch-scripts.yaml`: the scripts cached per host id and per host and repository.
#[derive(Debug, Clone, Default, PartialEq, Eq, serde::Serialize, serde::Deserialize)]
pub struct LaunchScriptRecord {
    /// Launch scripts cached per host id (#host-launch 1/5).
    #[serde(default)]
    pub launch_scripts: Vec<HostLaunchScriptSet>,
    /// Worktree launch scripts cached per host and repository (#host-launch 5/5).
    #[serde(default)]
    pub worktree_scripts: Vec<WorktreeLaunchScriptSet>,
    /// Keys a newer writer left that this version does not know; carried through a rewrite so
    /// an update never drops them.
    #[serde(default, flatten)]
    pub extra: serde_yaml::Mapping,
}

/// Reads and writes a tddy home's `hosts/launch-scripts.yaml`.
#[derive(Debug, Clone)]
pub struct LaunchScriptStore {
    fs: Arc<dyn tddy_fs_contract::Fs>,
}

impl LaunchScriptStore {
    pub fn new(fs: Arc<dyn tddy_fs_contract::Fs>) -> Self {
        Self { fs }
    }

    /// The launch scripts file of the tddy home `tddy_home`.
    pub fn path_in(tddy_home: &Path) -> PathBuf {
        tddy_home.join(LAUNCH_SCRIPTS_FILE)
    }

    /// The record in `tddy_home`; an absent (or blank) file is an empty record. A file that
    /// cannot be read or parsed is an error, never an empty record.
    pub fn load(&self, tddy_home: &Path) -> Result<LaunchScriptRecord, RosterError> {
        let path = Self::path_in(tddy_home);
        let text = match self.fs.read_to_string(&path) {
            Ok(text) => text,
            Err(err) if err.kind() == io::ErrorKind::NotFound => {
                return Ok(LaunchScriptRecord::default());
            }
            Err(err) => {
                return Err(RosterError::Store(format!(
                    "read {}: {err}",
                    path.display()
                )));
            }
        };
        if text.trim().is_empty() {
            return Ok(LaunchScriptRecord::default());
        }
        serde_yaml::from_str(&text)
            .map_err(|err| RosterError::Store(format!("parse {}: {err}", path.display())))
    }

    /// Put `body` as the launch script `name` cached for `host_id`, replacing any script of
    /// that name, and return the stored script with its hash (#host-launch 1/5). A put of the
    /// very body already installed leaves it recorded installed; any other body clears that
    /// (#host-launch 2/5).
    pub fn put_launch_script(
        &self,
        tddy_home: &Path,
        host_id: &str,
        name: &str,
        body: &str,
        now_unix_ms: u64,
    ) -> Result<HostLaunchScript, RosterError> {
        check_script_name(name)?;
        let sha256 = launch_script_sha256(body);
        let installed_sha256 = self
            .load(tddy_home)?
            .launch_scripts
            .iter()
            .find(|set| set.host_id == host_id)
            .and_then(|set| set.scripts.iter().find(|script| script.name == name))
            .filter(|existing| existing.sha256 == sha256)
            .and_then(|existing| existing.installed_sha256.clone());
        let stored = HostLaunchScript {
            name: name.to_string(),
            body: body.to_string(),
            sha256,
            updated_unix_ms: now_unix_ms,
            installed_sha256,
        };
        self.update(tddy_home, |record| {
            match record
                .launch_scripts
                .iter_mut()
                .find(|set| set.host_id == host_id)
            {
                Some(set) => match set.scripts.iter_mut().find(|s| s.name == name) {
                    Some(existing) => *existing = stored.clone(),
                    None => set.scripts.push(stored.clone()),
                },
                None => record.launch_scripts.push(HostLaunchScriptSet {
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
        tddy_home: &Path,
        host_id: &str,
    ) -> Result<HostLaunchScriptSet, RosterError> {
        Ok(self
            .load(tddy_home)?
            .launch_scripts
            .into_iter()
            .find(|set| set.host_id == host_id)
            .unwrap_or(HostLaunchScriptSet {
                host_id: host_id.to_string(),
                scripts: Vec::new(),
            }))
    }

    /// Record that the script `name` cached for `host_id` is installed on the host with hash
    /// `sha256` (#host-launch 2/5). Putting a new body for that name clears it. A host or name
    /// with nothing cached is refused, and nothing is written.
    pub fn record_installed_launch_script(
        &self,
        tddy_home: &Path,
        host_id: &str,
        name: &str,
        sha256: &str,
    ) -> Result<(), RosterError> {
        let cached = self
            .load(tddy_home)?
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
        self.update(tddy_home, |record| {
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

    /// Put `body` as the worktree launch script `name` cached for `host_id` and the repository
    /// `repo_key`, replacing any script of that name (#host-launch 5/5). A worktree set carries
    /// no installed hash of its own: the install record stays host-scope only, and a put always
    /// records a fresh script.
    pub fn put_worktree_launch_script(
        &self,
        tddy_home: &Path,
        host_id: &str,
        repo_key: &str,
        name: &str,
        body: &str,
        now_unix_ms: u64,
    ) -> Result<HostLaunchScript, RosterError> {
        check_script_name(name)?;
        let stored = HostLaunchScript {
            name: name.to_string(),
            body: body.to_string(),
            sha256: launch_script_sha256(body),
            updated_unix_ms: now_unix_ms,
            installed_sha256: None,
        };
        self.update(tddy_home, |record| {
            match record
                .worktree_scripts
                .iter_mut()
                .find(|set| set.host_id == host_id && set.repo_key == repo_key)
            {
                Some(set) => match set.scripts.iter_mut().find(|s| s.name == name) {
                    Some(existing) => *existing = stored.clone(),
                    None => set.scripts.push(stored.clone()),
                },
                None => record.worktree_scripts.push(WorktreeLaunchScriptSet {
                    host_id: host_id.to_string(),
                    repo_key: repo_key.to_string(),
                    scripts: vec![stored.clone()],
                }),
            }
        })?;
        Ok(stored)
    }

    /// The worktree launch scripts cached for `host_id` and `repo_key`; an empty set when none
    /// were put.
    pub fn worktree_launch_scripts(
        &self,
        tddy_home: &Path,
        host_id: &str,
        repo_key: &str,
    ) -> Result<WorktreeLaunchScriptSet, RosterError> {
        Ok(self
            .load(tddy_home)?
            .worktree_scripts
            .into_iter()
            .find(|set| set.host_id == host_id && set.repo_key == repo_key)
            .unwrap_or(WorktreeLaunchScriptSet {
                host_id: host_id.to_string(),
                repo_key: repo_key.to_string(),
                scripts: Vec::new(),
            }))
    }

    /// Change the record in `tddy_home` and write it back, creating its directory.
    fn update(
        &self,
        tddy_home: &Path,
        change: impl FnOnce(&mut LaunchScriptRecord),
    ) -> Result<LaunchScriptRecord, RosterError> {
        let path = Self::path_in(tddy_home);
        let mut record = self.load(tddy_home)?;
        change(&mut record);
        let text = serde_yaml::to_string(&record)
            .map_err(|err| RosterError::Store(format!("serialize {}: {err}", path.display())))?;
        if let Some(dir) = path.parent() {
            self.fs
                .create_dir_all(dir)
                .map_err(|err| RosterError::Store(format!("create {}: {err}", dir.display())))?;
        }
        self.fs
            .write_atomic(&path, text.as_bytes(), None)
            .map_err(|err| RosterError::Store(format!("write {}: {err}", path.display())))?;
        Ok(record)
    }
}

impl CachedLaunchScripts for LaunchScriptStore {
    fn host_scripts(&self, tddy_home: &Path) -> Result<Vec<HostLaunchScriptSet>, RosterError> {
        Ok(self.load(tddy_home)?.launch_scripts)
    }

    fn worktree_scripts(
        &self,
        tddy_home: &Path,
    ) -> Result<Vec<WorktreeLaunchScriptSet>, RosterError> {
        Ok(self.load(tddy_home)?.worktree_scripts)
    }
}

/// A launch script name is a plain file name on the target: non-empty, no directory separator,
/// no parent reference — never a path.
fn check_script_name(name: &str) -> Result<(), RosterError> {
    if name.is_empty() || name.contains('/') || name.contains('\\') || name.contains("..") {
        return Err(RosterError::Store(format!(
            "launch script name must be a plain file name, not {name:?}"
        )));
    }
    Ok(())
}
