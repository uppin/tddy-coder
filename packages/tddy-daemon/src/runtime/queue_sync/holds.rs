//! What holds a ready item back, on this daemon (`#queue-truth` 6/12): the daemon re-evaluates a
//! queue's holds whenever something that can change one happens — a session's lifecycle, a host
//! roster update (a host's disk and shutdown ride on those), an edit of the queue's limits — and
//! writes each item's `limits.*` signals through the queue's door. No timer runs it.
//!
//! The facts outside the queue come from the host roster: each host's free disk and scheduled
//! shutdown. Every item is taken to start on the queue's own host, which is the host the roster
//! knows this daemon by.
//!
//! TODO(readiness-limits): the CI-slot count needs the GitHub inbox's running checks, which the
//! per-queue inbox subscription of `#queue-truth` 7/12 (pr-state) brings; until it lands no item
//! counts against the CI slots here.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_fs_contract::Fs;
use tddy_host_roster::{HostRoster, RosterUpdate};
use tddy_host_roster_api::api::roster_values::DiskReading;
use tddy_host_service::host_roster_port::RosterCaller;
use tddy_work_queue::api::state_sync::{
    HoldFacts, HoldFactsSource, HoldsRefresh, HostFacts, StateSyncError,
};
use tddy_work_queue::state_sync::ReadinessHoldsSync;
use tokio::sync::broadcast;

use super::QueueSyncHost;

/// The roster the facts are read from, and who reads it.
struct RosterAccess {
    roster: Arc<HostRoster>,
    config: Arc<DaemonConfig>,
    /// This daemon's host id on a roster.
    local_host_id: String,
}

/// The holds' state on a [`QueueSyncHost`].
#[derive(Default)]
pub(super) struct HoldsState {
    roster: OnceLock<RosterAccess>,
    /// The queues whose holds were evaluated, by owner session, with the OS user that owns them.
    owners: Mutex<HashMap<String, String>>,
}

/// [`HoldFactsSource`] over a session's host roster.
struct RosterHoldFacts {
    roster: Arc<HostRoster>,
    caller: RosterCaller,
    local_host_id: String,
    queues: SessionWorkQueues,
}

#[async_trait]
impl HoldFactsSource for RosterHoldFacts {
    async fn facts(&self, queue_owner_session_id: &str) -> Result<HoldFacts, String> {
        let views = self
            .roster
            .view(&self.caller, queue_owner_session_id)
            .await
            .map_err(|error| error.to_string())?;
        let hosts = views
            .iter()
            .map(|view| {
                let free_disk_bytes = match view.disk {
                    DiskReading::Measured(disk) => Some(disk.free_bytes),
                    DiskReading::NeedsNewerDaemon | DiskReading::NotMeasured => None,
                };
                let shutdown_at_unix_ms = view
                    .lifecycle
                    .as_ref()
                    .and_then(|lifecycle| lifecycle.shutdown_at_unix_ms);
                (
                    view.entry.host_id.clone(),
                    HostFacts {
                        free_disk_bytes,
                        shutdown_at_unix_ms,
                    },
                )
            })
            .collect();
        let record = self
            .queues
            .read(queue_owner_session_id)
            .map_err(|error| error.to_string())?;
        let host_of_item = record
            .map(|record| {
                record
                    .queue
                    .nodes
                    .iter()
                    .map(|item| (item.node_id.clone(), self.local_host_id.clone()))
                    .collect()
            })
            .unwrap_or_default();
        Ok(HoldFacts {
            host_of_item,
            hosts,
            ..Default::default()
        })
    }
}

#[async_trait]
impl HoldsRefresh for QueueSyncHost {
    async fn refresh_holds(&self, os_user: &str, queue_owner_session_id: &str) {
        self.evaluate_holds(os_user, queue_owner_session_id).await;
    }
}

impl QueueSyncHost {
    /// Read the holds' facts from `roster` from now on, and re-evaluate on each of its updates and
    /// on a roster update. A second attach keeps the first.
    pub(super) fn attach_holds_roster(
        self: &Arc<Self>,
        roster: Arc<HostRoster>,
        config: Arc<DaemonConfig>,
    ) {
        let updates = roster.subscribe();
        let local_host_id =
            tddy_daemon_kernel::daemon_identity::local_instance_id_for_config(&config);
        let access = RosterAccess {
            roster,
            config,
            local_host_id,
        };
        if self.holds.roster.set(access).is_err() {
            log::error!("the holds' roster was attached twice; keeping the first");
            return;
        }
        spawn_holds_watch(Arc::clone(self), updates);
    }

    /// Re-evaluate the holds of the queue `owner` owns, as `os_user`'s: write what changed. Nothing
    /// happens before the roster is attached — a refresh without its facts would clear the holds
    /// they set.
    async fn evaluate_holds(&self, os_user: &str, owner: &str) {
        let Some(access) = self.holds.roster.get() else {
            return;
        };
        let Some(sessions_base) = (self.sessions_base_resolver)(os_user) else {
            return;
        };
        let Some(caller) = roster_caller_of(&access.config, os_user) else {
            log::debug!(
                "no signed-in person is mapped to OS user {os_user}: its holds are not read"
            );
            return;
        };
        let fs: Arc<dyn Fs> = Arc::new(tddy_fs::DiskFs);
        let queues_of =
            || SessionWorkQueues::with_fs(sessions_base.join("sessions"), Arc::clone(&fs));
        let facts = RosterHoldFacts {
            roster: Arc::clone(&access.roster),
            caller,
            local_host_id: access.local_host_id.clone(),
            queues: queues_of(),
        };
        let sync = ReadinessHoldsSync::new(
            queues_of(),
            Arc::new(self.store_door(os_user, &sessions_base, &fs)),
            Arc::new(facts),
            Arc::new(tddy_daemon_kernel::now_unix_ms),
        );
        match sync.refresh(owner).await {
            Ok(()) => {
                self.holds
                    .owners
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(owner.to_string(), os_user.to_string());
            }
            Err(StateSyncError::NoQueue { .. }) => {
                self.holds
                    .owners
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(owner);
            }
            Err(error) => log::warn!("the holds of queue {owner} were not refreshed: {error}"),
        }
    }

    /// A roster update for `session_id`: re-evaluate its queue, when it owns one here.
    async fn refresh_session(&self, session_id: &str) {
        let Some(os_user) = self.os_user_of_session(session_id) else {
            return;
        };
        self.evaluate_holds(&os_user, session_id).await;
    }

    /// Re-evaluate every queue this daemon has evaluated before.
    async fn refresh_known(&self) {
        let known: Vec<(String, String)> = self
            .holds
            .owners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .iter()
            .map(|(owner, os_user)| (owner.clone(), os_user.clone()))
            .collect();
        for (owner, os_user) in known {
            self.evaluate_holds(&os_user, &owner).await;
        }
    }

    /// The OS user whose sessions hold `session_id`: the one its queue was seen under, else the first
    /// mapped user whose sessions directory has it.
    fn os_user_of_session(&self, session_id: &str) -> Option<String> {
        if let Some(os_user) = self
            .holds
            .owners
            .lock()
            .unwrap_or_else(|e| e.into_inner())
            .get(session_id)
        {
            return Some(os_user.clone());
        }
        let access = self.holds.roster.get()?;
        access
            .config
            .users
            .snapshot()
            .into_iter()
            .find_map(|mapping| {
                let base = (self.sessions_base_resolver)(&mapping.os_user)?;
                tddy_core::unified_session_dir_path(&base, session_id)
                    .is_dir()
                    .then_some(mapping.os_user)
            })
    }
}

/// Who reads the roster for `os_user`'s sessions: the signed-in person the daemon maps to it.
fn roster_caller_of(config: &DaemonConfig, os_user: &str) -> Option<RosterCaller> {
    config
        .users
        .snapshot()
        .into_iter()
        .find(|mapping| mapping.os_user == os_user)
        .map(|mapping| RosterCaller {
            subject: mapping.github_user,
            os_user: mapping.os_user,
        })
}

/// Re-evaluate on each roster update, for the life of the daemon. Nothing runs on a timer: a
/// host's disk and shutdown reach here as roster updates, a session's lifecycle and a queue's limits
/// as their own events.
fn spawn_holds_watch(host: Arc<QueueSyncHost>, mut updates: broadcast::Receiver<RosterUpdate>) {
    tokio::spawn(async move {
        loop {
            match updates.recv().await {
                Ok(update) => host.refresh_session(&update.session_id).await,
                // Updates were dropped: which queues they touched is unknown, so all are read again.
                Err(broadcast::error::RecvError::Lagged(_)) => host.refresh_known().await,
                Err(broadcast::error::RecvError::Closed) => return,
            }
        }
    });
}
