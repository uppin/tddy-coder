//! A queue's trunk on this daemon (`#queue-truth` 12/12): the daemon reads the trunk again when
//! something that can change it is announced — a commit landing on the trunk an orchestrator
//! watches (the bus's `TrunkCommit`), or the checks at the tip the queue keeps settling (an inbox
//! `Checks` event naming that tip) — and writes what changed through the queue's own door. No
//! timer runs it. The daemon's start is one such event: every queue with a pull request has its
//! trunk read once then, so that a merge armed before a restart does not go through on a trunk
//! nobody has looked at.
//!
//! What the trunk is read with comes from the host's GitHub inbox; it is attached once the host
//! exists, and until then nothing is read.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, OnceLock};

use async_trait::async_trait;
use tddy_changeset_api::api::session_work_queue::SessionWorkQueues;
use tddy_daemon_kernel::config::DaemonConfig;
use tddy_work_queue::api::state_sync::{StateSyncError, TrunkReadings, TrunkRefresh};
use tddy_work_queue::state_sync::QueueTrunkSync;

use super::QueueSyncHost;

/// What reads `os_user`'s queues' trunk: the host's inbox over `queues`, reading as the signed-in
/// person the OS user is mapped to, or `None` on a host with no inbox.
pub(in crate::runtime) type TrunkReadingsFor = Arc<
    dyn Fn(&str, Option<String>, SessionWorkQueues) -> Option<Arc<dyn TrunkReadings>> + Send + Sync,
>;

/// What trunks are read with, and as whom.
struct Reader {
    readings: TrunkReadingsFor,
    config: Arc<DaemonConfig>,
}

/// The trunk's state on a [`QueueSyncHost`].
#[derive(Default)]
pub(super) struct TrunkHooks {
    reader: OnceLock<Reader>,
    /// The queues whose trunk was read, by owner session, with the OS user that owns them.
    owners: Mutex<HashMap<String, String>>,
}

#[async_trait]
impl TrunkRefresh for QueueSyncHost {
    async fn refresh_trunk(&self, os_user: &str, queue_owner_session_id: &str) {
        self.read_trunk(os_user, queue_owner_session_id).await;
    }
}

impl QueueSyncHost {
    /// Read queues' trunks with `readings` from now on, as the persons `config` maps the OS users
    /// to. A second attach keeps the first.
    pub(in crate::runtime) fn attach_trunk_readings(
        &self,
        config: Arc<DaemonConfig>,
        readings: TrunkReadingsFor,
    ) {
        if self.trunk.reader.set(Reader { readings, config }).is_err() {
            log::error!("the trunk readings were attached twice; keeping the first");
        }
    }

    /// Read the trunk of the queue `owner` owns again, as `os_user`'s, and record what changed. A
    /// queue not held here, or a trunk that cannot be read now, changes nothing; the next
    /// announcement reads it again.
    async fn read_trunk(&self, os_user: &str, owner: &str) {
        let Some(reader) = self.trunk.reader.get() else {
            return;
        };
        let github_subject = reader
            .config
            .users
            .snapshot()
            .into_iter()
            .find(|mapping| mapping.os_user == os_user)
            .map(|mapping| mapping.github_user);
        let (Some((queues, door)), Some((read_queues, _))) = (
            self.local_queue_door(os_user),
            self.local_queue_door(os_user),
        ) else {
            return;
        };
        let Some(readings) = (reader.readings)(os_user, github_subject, read_queues) else {
            return;
        };
        let sync = QueueTrunkSync::new(
            queues,
            door,
            readings,
            Arc::new(tddy_daemon_kernel::now_unix_ms),
        );
        match sync.refresh(owner).await {
            Ok(()) => {
                self.trunk
                    .owners
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .insert(owner.to_string(), os_user.to_string());
            }
            Err(StateSyncError::NoQueue { .. }) => {
                self.trunk
                    .owners
                    .lock()
                    .unwrap_or_else(|e| e.into_inner())
                    .remove(owner);
            }
            Err(error) => log::warn!("the trunk of queue {owner} was not read: {error}"),
        }
    }

    /// The checks at commit `sha` settled: read again the trunk of each queue that keeps `sha` as
    /// its tip.
    pub(in crate::runtime) async fn on_checks_at(&self, sha: &str) {
        let keeping: Vec<(String, String)> = {
            let owners = self.trunk.owners.lock().unwrap_or_else(|e| e.into_inner());
            owners
                .iter()
                .filter(|(owner, os_user)| self.keeps_tip(os_user, owner, sha))
                .map(|(owner, os_user)| (owner.clone(), os_user.clone()))
                .collect()
        };
        for (owner, os_user) in keeping {
            self.read_trunk(&os_user, &owner).await;
        }
    }

    /// Whether `owner`'s queue keeps `sha` as its trunk's tip.
    fn keeps_tip(&self, os_user: &str, owner: &str, sha: &str) -> bool {
        self.local_queue_door(os_user)
            .and_then(|(queues, _)| queues.read(owner).ok().flatten())
            .and_then(|record| record.queue.trunk)
            .is_some_and(|trunk| trunk.tip_sha == sha)
    }

    /// Once, at the daemon's start: read the trunk of every queue of the OS users the attached
    /// config maps that has a pull request to hold. The queues are read one after the other, off
    /// the startup path. Nothing is read before the readings are attached.
    pub(in crate::runtime) fn sweep_trunks(self: &Arc<Self>) {
        let Some(reader) = self.trunk.reader.get() else {
            return;
        };
        let host = Arc::clone(self);
        let users: Vec<String> = reader
            .config
            .users
            .snapshot()
            .into_iter()
            .map(|mapping| mapping.os_user)
            .collect();
        tokio::spawn(async move {
            for os_user in users {
                let Some((queues, _)) = host.local_queue_door(&os_user) else {
                    continue;
                };
                let records = queues.list_all().unwrap_or_else(|error| {
                    log::warn!("the queues of {os_user} were not listed: {error}");
                    Vec::new()
                });
                let owners: Vec<String> = records
                    .into_iter()
                    .filter(|record| record.queue.nodes.iter().any(|item| item.pr.is_some()))
                    .map(|record| record.owner_session_id)
                    .collect();
                for owner in owners {
                    host.read_trunk(&os_user, &owner).await;
                }
            }
        });
    }
}
