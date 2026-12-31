//! The live-state probe of a roster: per host, the running lifecycle task, the lifecycle
//! state on its cadence (30 s, 5 s while a task runs) and free disk (at most every 5 min,
//! only while the host runs), kept in the roster's per-host cache.

use tddy_host_roster_api::api::roster_values::{
    DiskReading, Reachability, RosterEntry, RosterError, RosterHostView, RunningTaskRef,
};
use tddy_host_service_api::api::host_lifecycle::{
    HostLifecycleError, HostLifecycleState, HostPower,
};
use tddy_host_service_api::api::host_roster_port::RosterCaller;
use tddy_task_api::api::{TaskFilter, TaskState};

use crate::ports::DiskProbeFailure;
use crate::roster::{HostRoster, ResolvedSession};
use crate::{ACTIVE_TASK_POLL_INTERVAL, DISK_PROBE_INTERVAL, POLL_INTERVAL};

#[derive(Debug, Clone, Default)]
pub(crate) struct HostCache {
    lifecycle: Option<HostLifecycleState>,
    disk: DiskReading,
    state_probed_ms: Option<u64>,
    disk_probed_ms: Option<u64>,
}

impl HostRoster {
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

    /// How often a host's lifecycle is re-resolved: faster while one of its lifecycle tasks
    /// runs, so the view follows an operation instead of lagging a full poll behind it.
    fn state_interval_ms(running_task: &Option<RunningTaskRef>) -> u64 {
        if running_task.is_some() {
            ACTIVE_TASK_POLL_INTERVAL
        } else {
            POLL_INTERVAL
        }
        .as_millis() as u64
    }

    /// The last probe's findings for a host; a missing entry means never probed, so every
    /// cadence reads as due.
    fn cached_host(&self, host_id: &str) -> HostCache {
        self.hosts
            .lock()
            .expect("host cache is only held briefly")
            .get(host_id)
            .cloned()
            .unwrap_or_default()
    }

    /// Keep what this probe learned for the next cadence check.
    fn store_host(
        &self,
        host_id: &str,
        lifecycle: &Option<HostLifecycleState>,
        disk: DiskReading,
        state_probed_ms: Option<u64>,
        disk_probed_ms: Option<u64>,
    ) {
        self.hosts
            .lock()
            .expect("host cache is only held briefly")
            .insert(
                host_id.to_string(),
                HostCache {
                    lifecycle: lifecycle.clone(),
                    disk,
                    state_probed_ms,
                    disk_probed_ms,
                },
            );
    }

    /// Resolve a host's lifecycle. Any failure (resolving the host or reading its state) means
    /// the host does not answer: no lifecycle, unreachable, and the disk probe is skipped
    /// (the `bool`). Reachability carries the provider's words for diagnostics.
    async fn probe_state(
        &self,
        caller: &RosterCaller,
        host_id: &str,
    ) -> (Option<HostLifecycleState>, Reachability, bool) {
        match self.deps.lifecycles.resolve(&caller.subject, host_id).await {
            Ok(lifecycle_of) => match lifecycle_of.state().await {
                Ok(state) => (Some(state), Reachability::Reachable, false),
                Err(HostLifecycleError::Unreachable(why)) => {
                    (None, Reachability::Unreachable(why), true)
                }
                Err(other) => (None, Reachability::Unreachable(other.to_string()), true),
            },
            Err(other) => (None, Reachability::Unreachable(other.to_string()), true),
        }
    }

    /// Measure a host's disk when its power allows it and its cadence is due (`force` measures
    /// any running host); otherwise keep the last measurement untouched.
    async fn probe_disk(
        &self,
        caller: &RosterCaller,
        entry: &RosterEntry,
        lifecycle: &Option<HostLifecycleState>,
        current: (DiskReading, Option<u64>, Reachability),
        now: u64,
        force: bool,
    ) -> (DiskReading, Option<u64>, Reachability) {
        let (disk, disk_probed_ms, reachability) = current;
        let allowed = matches!(
            lifecycle.as_ref().map(|state| &state.power),
            Some(HostPower::Running) | Some(HostPower::Unknown(_))
        );
        let due = allowed
            && (force
                || disk_probed_ms.is_none_or(|last| {
                    now.saturating_sub(last) >= DISK_PROBE_INTERVAL.as_millis() as u64
                }));
        if !due {
            return (disk, disk_probed_ms, reachability);
        }
        match self
            .deps
            .disk
            .free_disk(&caller.subject, &entry.host_id, entry.kind)
            .await
        {
            Ok(measured) => (DiskReading::Measured(measured), Some(now), reachability),
            // A failed measurement keeps the last disk but marks the host unreachable; the
            // attempt still records its timestamp so a failing host does not spin the probe.
            Err(DiskProbeFailure::Unreachable(why)) => {
                (disk, Some(now), Reachability::Unreachable(why))
            }
            // A daemon that answers it does not know the disk method is there — its build just
            // predates the probe. The host stays as reachable as its state probe found it, and
            // its disk reads as needing a newer daemon, never as an unreachable host.
            Err(DiskProbeFailure::OlderDaemon) => {
                (DiskReading::NeedsNewerDaemon, Some(now), reachability)
            }
        }
    }

    /// Probe one host: refresh the lifecycle when its cadence is due, then the disk unless
    /// the lifecycle probe just failed. Timestamps are recorded even on failure, so the next
    /// cadence is measured from the attempt, not the last success.
    async fn probe_one(
        &self,
        caller: &RosterCaller,
        entry: RosterEntry,
        now: u64,
        force: bool,
    ) -> RosterHostView {
        let running_task = self.running_task_of(&entry.host_id).await;
        let interval_ms = Self::state_interval_ms(&running_task);
        let cached = self.cached_host(&entry.host_id);
        let state_due = force
            || cached
                .state_probed_ms
                .is_none_or(|last| now.saturating_sub(last) >= interval_ms);
        let mut lifecycle = cached.lifecycle.clone();
        let mut reachability = Reachability::Reachable;
        let mut skip_disk = false;
        let mut state_probed_ms = cached.state_probed_ms;
        if state_due {
            state_probed_ms = Some(now);
            let probed = self.probe_state(caller, &entry.host_id).await;
            lifecycle = probed.0;
            reachability = probed.1;
            skip_disk = probed.2;
        }
        let probed = if skip_disk {
            (cached.disk, cached.disk_probed_ms, reachability)
        } else {
            self.probe_disk(
                caller,
                &entry,
                &lifecycle,
                (cached.disk, cached.disk_probed_ms, reachability),
                now,
                force,
            )
            .await
        };
        let (disk, disk_probed_ms, reachability) = probed;
        self.store_host(
            &entry.host_id,
            &lifecycle,
            disk,
            state_probed_ms,
            disk_probed_ms,
        );
        RosterHostView {
            entry,
            reachability,
            lifecycle,
            running_task,
            disk,
        }
    }

    /// The entries with live state, probing each host whose cadence is due (`force` probes all).
    pub(crate) async fn probe_view(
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
            views.push(self.probe_one(caller, entry, now, force).await);
        }
        Ok(views)
    }
}
