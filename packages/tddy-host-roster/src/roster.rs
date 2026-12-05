//! `HostRoster`: a session's entries (automatic ∪ manual − removed), their live views, the changes
//! to them, and the per-host refresh cadences the poller drives.

use std::collections::HashMap;
use std::path::{Path, PathBuf};
use std::sync::{Arc, Mutex};

use tddy_host_service::host_lifecycle::{
    HostLifecycleError, HostLifecycleResolver, HostLifecycleState, HostPower,
};
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_task::{TaskFilter, TaskRegistry, TaskState};
use tokio::sync::broadcast;

use crate::model::{
    HostDisk, ManualHost, Reachability, RosterEntry, RosterError, RosterHostKind, RosterHostView,
    RosterOrigin, RosterUpdate, RunningTaskRef,
};
use crate::ports::{DiskProbe, HostDirectory, RosterClock, RosterSessionSource};
use crate::store::HostRosterStore;
use crate::{ACTIVE_TASK_POLL_INTERVAL, DISK_PROBE_INTERVAL, POLL_INTERVAL};

/// The sessions base (`<data>` holding `sessions/<id>`) of an OS user.
pub type SessionsBaseOf = Arc<dyn Fn(&str) -> Option<PathBuf> + Send + Sync>;

/// Everything a roster reads through.
pub struct HostRosterDeps {
    pub sessions_base_of: SessionsBaseOf,
    pub store: HostRosterStore,
    pub sessions: Arc<dyn RosterSessionSource>,
    pub directory: Arc<dyn HostDirectory>,
    pub lifecycles: Arc<dyn HostLifecycleResolver>,
    pub tasks: TaskRegistry,
    pub disk: Arc<dyn DiskProbe>,
    pub clock: Arc<dyn RosterClock>,
    /// This daemon's routing id: where a session's own host and its lifecycle tasks live.
    pub local_daemon_instance_id: String,
}

/// What the last probe of a host learned, and when each probe ran.
#[derive(Debug, Clone, Default)]
struct HostCache {
    lifecycle: Option<HostLifecycleState>,
    disk: Option<HostDisk>,
    state_probed_ms: Option<u64>,
    disk_probed_ms: Option<u64>,
}

/// A session that passed the ownership and path checks, with both dirs it reads.
struct ResolvedSession {
    base: PathBuf,
    dir: PathBuf,
}

/// The hosts rosters of the sessions this daemon holds.
pub struct HostRoster {
    deps: HostRosterDeps,
    updates: broadcast::Sender<RosterUpdate>,
    hosts: Mutex<HashMap<String, HostCache>>,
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
        if !dir.is_dir() {
            return Err(RosterError::NoSuchSession(session_id.to_string()));
        }
        Ok(ResolvedSession { base, dir })
    }

    /// The merged entries: automatic hosts in first-appearance order with their sessions, manual
    /// entries in place of (or after) them, removed automatic ones hidden.
    async fn merged_entries(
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

    /// The running lifecycle task of a host, if one of its tasks still runs.
    async fn running_task_of(&self, host_id: &str) -> Option<RunningTaskRef> {
        let filter = TaskFilter {
            host: Some(host_id.to_string()),
            states: vec![TaskState::Pending, TaskState::Running],
            ..Default::default()
        };
        self.deps
            .tasks
            .list_matching(&filter)
            .await
            .into_iter()
            .next()
            .map(|handle| RunningTaskRef {
                task_id: handle.id.0.clone(),
                daemon_instance_id: self.deps.local_daemon_instance_id.clone(),
                kind: handle.kind.clone(),
            })
    }

    /// The entries with live state, probing each host whose cadence is due (`force` probes all).
    async fn probe_view(
        &self,
        caller: &RosterCaller,
        session_id: &str,
        resolved: &ResolvedSession,
        force: bool,
    ) -> Result<Vec<RosterHostView>, RosterError> {
        let entries = self
            .merged_entries(&resolved.base, session_id, &resolved.dir)
            .await?;
        let now = self.deps.clock.now_unix_ms();
        let mut views = Vec::with_capacity(entries.len());
        for entry in entries {
            let running_task = self.running_task_of(&entry.host_id).await;
            let state_interval_ms = if running_task.is_some() {
                ACTIVE_TASK_POLL_INTERVAL
            } else {
                POLL_INTERVAL
            }
            .as_millis() as u64;
            let cached: HostCache = self
                .hosts
                .lock()
                .expect("host cache is only held briefly")
                .get(&entry.host_id)
                .cloned()
                .unwrap_or_default();
            let state_due = force
                || cached
                    .state_probed_ms
                    .is_none_or(|last| now.saturating_sub(last) >= state_interval_ms);
            let mut lifecycle = cached.lifecycle.clone();
            let mut disk = cached.disk;
            let mut reachability = Reachability::Reachable;
            let mut skip_disk = false;
            let mut state_probed_ms = cached.state_probed_ms;
            let mut disk_probed_ms = cached.disk_probed_ms;
            if state_due {
                state_probed_ms = Some(now);
                match self
                    .deps
                    .lifecycles
                    .resolve(&caller.subject, &entry.host_id)
                    .await
                {
                    Ok(lifecycle_of) => match lifecycle_of.state().await {
                        Ok(state) => {
                            lifecycle = Some(state);
                        }
                        Err(HostLifecycleError::Unreachable(why)) => {
                            reachability = Reachability::Unreachable(why);
                            lifecycle = None;
                            skip_disk = true;
                        }
                        Err(other) => {
                            reachability = Reachability::Unreachable(other.to_string());
                            lifecycle = None;
                            skip_disk = true;
                        }
                    },
                    Err(other) => {
                        reachability = Reachability::Unreachable(other.to_string());
                        lifecycle = None;
                        skip_disk = true;
                    }
                }
            }
            if !skip_disk {
                let disk_allowed = matches!(
                    lifecycle.as_ref().map(|state| &state.power),
                    Some(HostPower::Running) | Some(HostPower::Unknown(_))
                );
                let disk_due = disk_allowed
                    && (force
                        || cached.disk_probed_ms.is_none_or(|last| {
                            now.saturating_sub(last) >= DISK_PROBE_INTERVAL.as_millis() as u64
                        }));
                if disk_due {
                    disk_probed_ms = Some(now);
                    match self
                        .deps
                        .disk
                        .free_disk(&caller.subject, &entry.host_id, entry.kind)
                        .await
                    {
                        Ok(measured) => {
                            disk = Some(measured);
                        }
                        Err(why) => {
                            reachability = Reachability::Unreachable(why);
                        }
                    }
                }
            }
            self.hosts
                .lock()
                .expect("host cache is only held briefly")
                .insert(
                    entry.host_id.clone(),
                    HostCache {
                        lifecycle: lifecycle.clone(),
                        disk,
                        state_probed_ms,
                        disk_probed_ms,
                    },
                );
            views.push(RosterHostView {
                entry,
                reachability,
                lifecycle,
                running_task,
                disk,
            });
        }
        Ok(views)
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

    /// Every roster change from now on.
    pub fn subscribe(&self) -> broadcast::Receiver<RosterUpdate> {
        self.updates.subscribe()
    }
}
