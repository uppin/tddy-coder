//! Writing item state to a queue wherever it is held (`#queue-truth` 4/12): through this daemon's
//! door when the queue is here, else into the outbox and on to the queue's host.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::changeset::QueueChange;
use tddy_work_queue_rules::item_signals::SignalWrite;
use tddy_work_queue_rules::sync_retry::{HealthChange, RouteHealth};

use super::outbox::SyncOutbox;
use crate::api::state_sync::{
    QueueHostRoute, QueueStateSync, RemoteItemSignals, RouteAnnouncement, RouteAnnouncer,
    RouteError, RoutedItemRef, StateSyncError,
};

/// A door that routes: local writes through `local`, remote ones through the outbox and `route`.
pub struct RoutedStateSync {
    local: Arc<dyn QueueStateSync>,
    route: Arc<dyn QueueHostRoute>,
    outbox: SyncOutbox,
    announcer: Arc<dyn RouteAnnouncer>,
    this_daemon_instance_id: String,
    clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    health: Mutex<BTreeMap<String, RouteHealth>>,
    /// Taking a sequence and keeping the batch under it is one step, so batches enter the outbox in
    /// sequence order.
    sending: Mutex<()>,
    /// One delivery pass at a time: a slow older pass must not land a stale state after a newer one.
    delivering: tokio::sync::Mutex<()>,
}

impl RoutedStateSync {
    pub fn new(
        local: Arc<dyn QueueStateSync>,
        route: Arc<dyn QueueHostRoute>,
        outbox: SyncOutbox,
        announcer: Arc<dyn RouteAnnouncer>,
        this_daemon_instance_id: impl Into<String>,
        clock: Arc<dyn Fn() -> u64 + Send + Sync>,
    ) -> Self {
        Self {
            local,
            route,
            outbox,
            announcer,
            this_daemon_instance_id: this_daemon_instance_id.into(),
            clock,
            health: Mutex::new(BTreeMap::new()),
            sending: Mutex::new(()),
            delivering: tokio::sync::Mutex::new(()),
        }
    }

    /// Apply `writes` to `item` as `source`. A queue held here answers its changes; a queue on
    /// another daemon answers none here — the batch is kept and sent (see [`Self::deliver_pending`]).
    pub async fn apply(
        &self,
        item: &RoutedItemRef,
        writes: &[SignalWrite],
        source: &str,
    ) -> Result<Vec<QueueChange>, StateSyncError> {
        if writes.is_empty() {
            return Ok(Vec::new());
        }
        let queue_host = item.queue_daemon_instance_id.as_str();
        if queue_host.is_empty() || queue_host == self.this_daemon_instance_id {
            return self.local.apply(&item.item, writes, source).await;
        }
        let _sending = self.sending.lock().unwrap_or_else(|p| p.into_inner());
        let batch = RemoteItemSignals {
            item: item.item.clone(),
            writes: writes.to_vec(),
            source: source.to_string(),
            origin_daemon_instance_id: self.this_daemon_instance_id.clone(),
            sequence: self.outbox.next_sequence()?,
        };
        self.outbox.enqueue(queue_host, batch)?;
        Ok(Vec::new())
    }

    /// One delivery pass over the outbox: each waiting batch is sent, acknowledged when its host
    /// applied it, kept otherwise; a route failing past the window is announced once, and again
    /// when it recovers. The daemon runs a pass on its retry timer and when a peer reconnects.
    pub async fn deliver_pending(&self) -> Result<(), StateSyncError> {
        let _pass = self.delivering.lock().await;
        let mut outcomes: BTreeMap<String, HostOutcome> = BTreeMap::new();
        for waiting in self.outbox.pending()? {
            let host = waiting.queue_daemon_instance_id;
            let batch = waiting.batch;
            let outcome = outcomes.entry(host.clone()).or_default();
            match self.route.deliver(&host, &batch).await {
                Ok(()) => {
                    outcome.delivered = true;
                    self.outbox
                        .acknowledge(&batch.origin_daemon_instance_id, batch.sequence)?;
                }
                Err(error) => {
                    log::warn!(
                        "work-queue sync to {host} failed, kept for retry: {}",
                        error.0
                    );
                    outcome.failed = Some(error);
                }
            }
        }
        for (host, outcome) in outcomes {
            self.report(host, outcome).await;
        }
        Ok(())
    }

    /// Tell the route's health what the pass did to `host`, and announce what that changes. A pass
    /// that also failed is a failing route, whatever else it delivered.
    async fn report(&self, host: String, outcome: HostOutcome) {
        let now = (self.clock)();
        let change = {
            let mut health = self.health.lock().unwrap_or_else(|p| p.into_inner());
            let route = health.entry(host.clone()).or_default();
            match &outcome.failed {
                Some(_) => route.failed(now),
                None if outcome.delivered => route.delivered(),
                None => None,
            }
        };
        let announcement = match (change, outcome.failed) {
            (Some(HealthChange::NowFailing { since_unix_ms }), Some(RouteError(reason))) => {
                RouteAnnouncement::Failing {
                    queue_daemon_instance_id: host,
                    since_unix_ms,
                    reason,
                }
            }
            (Some(HealthChange::Recovered), _) => RouteAnnouncement::Recovered {
                queue_daemon_instance_id: host,
            },
            _ => return,
        };
        self.announcer.announce(announcement).await;
    }
}

/// What one delivery pass did to one queue host.
#[derive(Default)]
struct HostOutcome {
    delivered: bool,
    /// The last failure of the pass.
    failed: Option<RouteError>,
}
