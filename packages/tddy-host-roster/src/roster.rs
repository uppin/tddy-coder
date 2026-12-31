//! `HostRoster`: a session's entries (automatic ∪ manual − removed), their live views, the changes
//! to them, and the per-host refresh cadences the poller drives.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use async_trait::async_trait;
use tddy_host_roster_api::api::launch_scripts::{
    HostLaunchScript, HostLaunchScriptSet, WorktreeLaunchScriptSet,
};
use tddy_host_roster_api::api::roster_values::{
    RosterEntry, RosterError, RosterHostKind, RosterHostView, RosterOrigin,
};
use tddy_host_roster_api::api::session_roster::SessionHostsRoster;
use tddy_host_roster_scripts::repo_key_for;
use tddy_host_service_api::api::host_lifecycle::HostLifecycleResolver;
use tddy_host_service_api::api::host_roster_port::RosterCaller;
use tddy_task_api::api::Tasks;
use tokio::sync::broadcast;

use crate::launch_script_store::LaunchScriptStore;
use crate::model::{ManualHost, RosterUpdate};
use crate::ports::{DiskProbe, HostDirectory, RosterClock, RosterSessionSource, ShellForHost};
use crate::probe::HostCache;
use crate::store::HostRosterStore;

/// The sessions base (`<data>` holding `sessions/<id>`) of an OS user.
pub type SessionsBaseOf = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Everything a roster reads through.
pub struct HostRosterDeps {
    pub sessions_base_of: SessionsBaseOf,
    /// Where a caller's session dir is looked up.
    pub fs: Arc<dyn tddy_fs_contract::Fs>,
    pub store: HostRosterStore,
    /// The launch scripts cached per host, in the tddy home (the sessions base) of the caller —
    /// one copy per host, whichever session put it, so every start on the host reads it.
    pub launch_scripts: LaunchScriptStore,
    pub sessions: Arc<dyn RosterSessionSource>,
    pub directory: Arc<dyn HostDirectory>,
    pub lifecycles: Arc<dyn HostLifecycleResolver>,
    pub tasks: Arc<dyn Tasks>,
    pub disk: Arc<dyn DiskProbe>,
    /// The remote shell of an SSH / Coder / VM host, for installs and probes.
    pub shells: Arc<dyn ShellForHost>,
    pub clock: Arc<dyn RosterClock>,
    /// This daemon's routing id: where a session's own host and its lifecycle tasks live.
    pub local_daemon_instance_id: String,
}

/// What the last probe of a host learned, and when each probe ran.
#[derive(Debug, Clone, Default)]

/// A session that passed the ownership and path checks, with both dirs it reads.
pub(crate) struct ResolvedSession {
    /// The caller's tddy home: the sessions base holding `sessions/<id>` and `hosts/`.
    pub(crate) base: PathBuf,
    pub(crate) dir: PathBuf,
}

/// The hosts rosters of the sessions this daemon holds.
pub struct HostRoster {
    pub(crate) deps: HostRosterDeps,
    updates: broadcast::Sender<RosterUpdate>,
    pub(crate) hosts: Mutex<HashMap<String, HostCache>>,
    last_views: Mutex<HashMap<String, Vec<RosterHostView>>>,
}

impl HostRoster {
    pub fn new(deps: HostRosterDeps) -> Self {
        let (updates, _) = broadcast::channel(64);
        Self {
            deps,
            updates,
            hosts: Mutex::new(HashMap::new()),
            last_views: Mutex::new(HashMap::new()),
        }
    }

    /// The session dir of a caller holding the session; anything else is refused before any read.
    fn resolve(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<ResolvedSession, RosterError> {
        if session_id == "."
            || session_id == ".."
            || session_id.contains('/')
            || session_id.contains('\\')
        {
            return Err(RosterError::NoSuchSession(session_id.to_string()));
        }
        let base = (self.deps.sessions_base_of)(&caller.os_user)
            .ok_or_else(|| RosterError::NotOwner(session_id.to_string()))?;
        let dir = base.join("sessions").join(session_id);
        if !crate::is_dir(&*self.deps.fs, &dir) {
            return Err(RosterError::NoSuchSession(session_id.to_string()));
        }
        Ok(ResolvedSession { base, dir })
    }

    /// The merged entries: automatic hosts in first-appearance order with their sessions, manual
    /// entries in place of (or after) them, removed automatic ones hidden.
    pub(crate) async fn merged_entries(
        &self,
        base: &Path,
        session_id: &str,
        session_dir: &Path,
    ) -> Result<Vec<RosterEntry>, RosterError> {
        let record = self.deps.store.load(session_dir)?;
        let autos = self.deps.sessions.auto_hosts(base, session_id).await?;
        let mut order: Vec<String> = Vec::new();
        let mut by_id: HashMap<String, (String, RosterHostKind, Vec<String>)> = HashMap::new();
        for auto in &autos {
            let slot = by_id.entry(auto.host_id.clone()).or_insert_with(|| {
                order.push(auto.host_id.clone());
                (auto.label.clone(), auto.kind, Vec::new())
            });
            if !slot.2.iter().any(|via| via == &auto.via_session) {
                slot.2.push(auto.via_session.clone());
            }
        }
        let manual_by_id: HashMap<&str, &ManualHost> = record
            .manual
            .iter()
            .map(|manual| (manual.host_id.as_str(), manual))
            .collect();
        let manual_entry = |manual: &ManualHost| RosterEntry {
            host_id: manual.host_id.clone(),
            label: manual.label.clone(),
            kind: manual.kind,
            origin: RosterOrigin::Manual {
                added_unix_ms: manual.added_unix_ms,
            },
        };
        let mut entries = Vec::with_capacity(order.len() + record.manual.len());
        for id in &order {
            if let Some(manual) = manual_by_id.get(id.as_str()) {
                // Added back by hand: the manual entry wins over both the automatic one and its
                // removal.
                entries.push(manual_entry(manual));
            } else if !record.removed.iter().any(|removed| removed == id) {
                let (label, kind, via_sessions) =
                    by_id.get(id.as_str()).expect("merged just above");
                entries.push(RosterEntry {
                    host_id: id.clone(),
                    label: label.clone(),
                    kind: *kind,
                    origin: RosterOrigin::Auto {
                        via_sessions: via_sessions.clone(),
                    },
                });
            }
        }
        for manual in &record.manual {
            if !by_id.contains_key(manual.host_id.as_str()) {
                entries.push(manual_entry(manual));
            }
        }
        Ok(entries)
    }

    /// Publish the change when a previous view exists and differs; the current view always becomes
    /// the last one. A send failure only means nobody listens.
    fn note_view(
        &self,
        session_id: &str,
        previous: Option<Vec<RosterHostView>>,
        current: Vec<RosterHostView>,
        manual_add: Option<String>,
    ) {
        if let Some(previous) = previous {
            if previous != current {
                let _ = self.updates.send(RosterUpdate {
                    session_id: session_id.to_string(),
                    previous,
                    current: current.clone(),
                    manual_add,
                });
            }
        }
        self.last_views
            .lock()
            .expect("last views are only held briefly")
            .insert(session_id.to_string(), current);
    }

    /// The session's entries: automatic (merged per host) and manual, minus removed automatic ones.
    pub async fn entries(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterEntry>, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        self.merged_entries(&resolved.base, session_id, &resolved.dir)
            .await
    }

    /// The session's entries with their latest live state (refreshing hosts never probed yet).
    pub async fn view(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let current = self
            .probe_view(caller, session_id, &resolved, false)
            .await?;
        self.last_views
            .lock()
            .expect("last views are only held briefly")
            .insert(session_id.to_string(), current.clone());
        Ok(current)
    }

    /// Add `host_id` by hand (known to the host directory); answers its entry.
    pub async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterEntry, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let described = self
            .deps
            .directory
            .describe(&caller.subject, host_id)
            .await?;
        let previous = self.view(caller, session_id).await.ok();
        let now = self.deps.clock.now_unix_ms();
        let record = self.deps.store.update(&resolved.dir, |record| {
            record.removed.retain(|removed| removed != host_id);
            if let Some(manual) = record
                .manual
                .iter_mut()
                .find(|manual| manual.host_id == host_id)
            {
                // Already there by hand: refresh what the directory says, keep when it was added.
                manual.label = described.label.clone();
                manual.kind = described.kind;
            } else {
                record.manual.push(ManualHost {
                    host_id: host_id.to_string(),
                    label: described.label.clone(),
                    kind: described.kind,
                    added_unix_ms: now,
                });
            }
        })?;
        let stored = record
            .manual
            .iter()
            .find(|manual| manual.host_id == host_id)
            .expect("just upserted the manual entry");
        let entry = RosterEntry {
            host_id: stored.host_id.clone(),
            label: stored.label.clone(),
            kind: stored.kind,
            origin: RosterOrigin::Manual {
                added_unix_ms: stored.added_unix_ms,
            },
        };
        let current = self.probe_view(caller, session_id, &resolved, true).await?;
        self.note_view(session_id, previous, current, Some(host_id.to_string()));
        Ok(entry)
    }

    /// Cache `body` as the launch script `name` for `host_id` (#host-launch 1/5), in the
    /// caller's tddy home, where every start on the host reads it. The host must be on the
    /// caller's roster, or nothing is stored.
    pub async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<HostLaunchScript, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let on_roster = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?
            .iter()
            .any(|entry| entry.host_id == host_id);
        if !on_roster {
            return Err(RosterError::UnknownHost(host_id.to_string()));
        }
        let now = self.deps.clock.now_unix_ms();
        self.deps
            .launch_scripts
            .put_launch_script(&resolved.base, host_id, name, body, now)
    }

    /// The launch scripts cached for `host_id` in the caller's tddy home; an empty set for a
    /// roster host with none. A host that is not on the caller's roster is unknown, like a put to it.
    pub async fn launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<HostLaunchScriptSet, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let on_roster = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?
            .iter()
            .any(|entry| entry.host_id == host_id);
        if !on_roster {
            return Err(RosterError::UnknownHost(host_id.to_string()));
        }
        self.deps
            .launch_scripts
            .launch_scripts(&resolved.base, host_id)
    }

    /// Cache `body` as the worktree launch script `name` for `host_id` and the
    /// repository `repo`, in any clone-URL spelling (#host-launch 5/5). The host
    /// must be on the caller's roster, or nothing is stored.
    pub async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(HostLaunchScript, String), RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let on_roster = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?
            .iter()
            .any(|entry| entry.host_id == host_id);
        if !on_roster {
            return Err(RosterError::UnknownHost(host_id.to_string()));
        }
        let repo_key = repo_key_for(repo);
        let now = self.deps.clock.now_unix_ms();
        let stored = self.deps.launch_scripts.put_worktree_launch_script(
            &resolved.base,
            host_id,
            &repo_key,
            name,
            body,
            now,
        )?;
        Ok((stored, repo_key))
    }

    /// The worktree launch scripts cached for `host_id` and the repository `repo`,
    /// in any clone-URL spelling; an empty set for a roster host with none. A host
    /// that is not on the caller's roster is unknown, like a put to it.
    pub async fn worktree_launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
    ) -> Result<WorktreeLaunchScriptSet, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let on_roster = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?
            .iter()
            .any(|entry| entry.host_id == host_id);
        if !on_roster {
            return Err(RosterError::UnknownHost(host_id.to_string()));
        }
        let repo_key = repo_key_for(repo);
        self.deps
            .launch_scripts
            .worktree_launch_scripts(&resolved.base, host_id, &repo_key)
    }

    /// Install the launch scripts cached for `host_id` on that host and probe them
    /// there (#host-launch 2/5); answers the scripts as recorded and the probe's output.
    /// The host must be on the caller's roster. The installed hashes are recorded
    /// only when the whole install — every write and the probe — succeeded.
    pub async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let set = self.launch_script_set(caller, session_id, host_id).await?;
        let shell = self
            .deps
            .shells
            .shell_for(&caller.subject, host_id)
            .await
            .map_err(RosterError::Source)?;
        let outcome = crate::install::install_launch_scripts(&*shell, &set).await?;
        for script in &outcome.installed {
            self.deps.launch_scripts.record_installed_launch_script(
                &resolved.base,
                host_id,
                &script.name,
                &script.sha256,
            )?;
        }
        let recorded = self
            .deps
            .launch_scripts
            .launch_scripts(&resolved.base, host_id)?;
        Ok((recorded.scripts, outcome.probe_output))
    }

    /// Run only the installed start script's `--probe` on `host_id`'s host
    /// (#host-launch 2/5); starts nothing. The host must be on the caller's roster.
    pub async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<String, RosterError> {
        self.resolve(caller, session_id)?;
        self.launch_script_set(caller, session_id, host_id).await?;
        let shell = self
            .deps
            .shells
            .shell_for(&caller.subject, host_id)
            .await
            .map_err(RosterError::Source)?;
        crate::install::probe_launch_scripts(&*shell).await
    }

    /// The example launch script for `host_id`'s kind, resolved from the roster
    /// entry; the host must be on the caller's roster.
    pub async fn launch_script_example(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(&'static str, RosterHostKind), RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let kind = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?
            .into_iter()
            .find(|entry| entry.host_id == host_id)
            .map(|entry| entry.kind)
            .ok_or_else(|| RosterError::UnknownHost(host_id.to_string()))?;
        let body = crate::examples::example_launch_script(kind)?;
        Ok((body, kind))
    }

    /// Remove any entry; answers whether one was there.
    pub async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let present = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?
            .iter()
            .any(|entry| entry.host_id == host_id);
        if !present {
            return Ok(false);
        }
        let previous = self.view(caller, session_id).await.ok();
        let automatic = self
            .deps
            .sessions
            .auto_hosts(&resolved.base, session_id)
            .await?
            .iter()
            .any(|auto| auto.host_id == host_id);
        self.deps.store.update(&resolved.dir, |record| {
            record.manual.retain(|manual| manual.host_id != host_id);
            if automatic && !record.removed.iter().any(|removed| removed == host_id) {
                record.removed.push(host_id.to_string());
            }
        })?;
        let current = self.probe_view(caller, session_id, &resolved, true).await?;
        self.note_view(session_id, previous, current, None);
        Ok(true)
    }

    /// Probe the hosts whose cadence is due (30 s; 5 s while a lifecycle task runs; disk every 5 min)
    /// and publish an update when the view changed; answers the current view.
    pub async fn refresh_due(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let current = self
            .probe_view(caller, session_id, &resolved, false)
            .await?;
        let previous = self
            .last_views
            .lock()
            .expect("last views are only held briefly")
            .get(session_id)
            .cloned();
        self.note_view(session_id, previous, current.clone(), None);
        Ok(current)
    }

    /// Probe every host now (after an add, a remove or a lifecycle operation).
    pub async fn refresh_now(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let resolved = self.resolve(caller, session_id)?;
        let current = self.probe_view(caller, session_id, &resolved, true).await?;
        let previous = self
            .last_views
            .lock()
            .expect("last views are only held briefly")
            .get(session_id)
            .cloned();
        self.note_view(session_id, previous, current.clone(), None);
        Ok(current)
    }

    /// The host `host_id` of session `session_id`'s last view, as the activity publisher
    /// describes a lifecycle task's ending for it.
    pub(crate) fn last_view_of(&self, session_id: &str, host_id: &str) -> Option<RosterHostView> {
        self.last_views
            .lock()
            .expect("last views are only held briefly")
            .get(session_id)
            .and_then(|views| views.iter().find(|view| view.entry.host_id == host_id))
            .cloned()
    }

    /// Every roster change from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<RosterUpdate> {
        self.updates.subscribe()
    }
}

#[async_trait]
impl SessionHostsRoster for HostRoster {
    async fn entries(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterEntry>, RosterError> {
        HostRoster::entries(self, caller, session_id).await
    }

    async fn view(
        &self,
        caller: &RosterCaller,
        session_id: &str,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        HostRoster::view(self, caller, session_id).await
    }

    async fn add(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<RosterEntry, RosterError> {
        HostRoster::add(self, caller, session_id, host_id).await
    }

    async fn remove(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<bool, RosterError> {
        HostRoster::remove(self, caller, session_id, host_id).await
    }

    async fn put_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        name: &str,
        body: &str,
    ) -> Result<HostLaunchScript, RosterError> {
        HostRoster::put_launch_script(self, caller, session_id, host_id, name, body).await
    }

    async fn launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<HostLaunchScriptSet, RosterError> {
        HostRoster::launch_script_set(self, caller, session_id, host_id).await
    }

    async fn launch_script_example(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(&'static str, RosterHostKind), RosterError> {
        HostRoster::launch_script_example(self, caller, session_id, host_id).await
    }

    async fn install_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<(Vec<HostLaunchScript>, String), RosterError> {
        HostRoster::install_launch_scripts(self, caller, session_id, host_id).await
    }

    async fn probe_launch_scripts(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
    ) -> Result<String, RosterError> {
        HostRoster::probe_launch_scripts(self, caller, session_id, host_id).await
    }

    async fn put_worktree_launch_script(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
        name: &str,
        body: &str,
    ) -> Result<(HostLaunchScript, String), RosterError> {
        HostRoster::put_worktree_launch_script(self, caller, session_id, host_id, repo, name, body)
            .await
    }

    async fn worktree_launch_script_set(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        host_id: &str,
        repo: &str,
    ) -> Result<WorktreeLaunchScriptSet, RosterError> {
        HostRoster::worktree_launch_script_set(self, caller, session_id, host_id, repo).await
    }
}
