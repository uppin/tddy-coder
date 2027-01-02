//! Writing item state to a queue wherever it is held (`#queue-truth` 4/12): through this daemon's
//! door when the queue is here, else into the outbox and on to the queue's host.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::changeset::QueueChange;
use tddy_work_queue_rules::item_signals::SignalWrite;
use tddy_work_queue_rules::sync_retry::{HealthChange, RouteHealth};
use tokio::sync::Notify;

use super::outbox::SyncOutbox;
use crate::api::state_sync::{
    QueueHostRoute, QueueStateSync, RemoteItemSignals, RouteAnnouncement, RouteAnnouncer,
    RouteError, RoutedItemRef, SessionItemRef, StateSyncError,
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
    /// Woken when a batch enters the outbox, so the daemon's delivery loop need not poll for one.
    work: Arc<Notify>,
    /// The items each failing route was announced with, for the announcement that it recovered.
    told_failing: Mutex<BTreeMap<String, Vec<SessionItemRef>>>,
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
            work: Arc::new(Notify::new()),
            told_failing: Mutex::new(BTreeMap::new()),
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
        self.work.notify_one();
        Ok(Vec::new())
    }

    /// Woken whenever a batch enters the outbox; the daemon's delivery loop waits on it.
    pub fn work_waiting(&self) -> Arc<Notify> {
        Arc::clone(&self.work)
    }

    /// Whether any batch still waits for its queue's host.
    pub fn has_pending(&self) -> Result<bool, StateSyncError> {
        Ok(!self.outbox.pending()?.is_empty())
    }

    /// The items whose writes wait for `queue_daemon_instance_id`.
    fn waiting_for(&self, queue_daemon_instance_id: &str) -> Vec<SessionItemRef> {
        let waiting = self.outbox.pending().unwrap_or_default();
        waiting
            .into_iter()
            .filter(|batch| batch.queue_daemon_instance_id == queue_daemon_instance_id)
            .map(|batch| batch.batch.item)
            .collect()
    }

    /// `#queue-truth` 11/12: apply `writes` and, for a queue on another daemon, send them now and
    /// answer only once that daemon has them. Not delivered → `Err` naming the daemon and the
    /// route's reason, the batch still in the outbox for the next pass (which the daemon's delivery
    /// loop is woken for) — the caller is told now, and nothing is lost.
    pub async fn apply_confirmed(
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
        let pass = self.delivering.lock().await;
        let (origin, sequence) = {
            let _sending = self.sending.lock().unwrap_or_else(|p| p.into_inner());
            let batch = RemoteItemSignals {
                item: item.item.clone(),
                writes: writes.to_vec(),
                source: source.to_string(),
                origin_daemon_instance_id: self.this_daemon_instance_id.clone(),
                sequence: self.outbox.next_sequence()?,
            };
            let kept = (batch.origin_daemon_instance_id.clone(), batch.sequence);
            self.outbox.enqueue(queue_host, batch)?;
            kept
        };
        let outcomes = self.send_waiting().await?;
        let still_waiting = self.outbox.pending()?.into_iter().any(|waiting| {
            waiting.batch.origin_daemon_instance_id == origin && waiting.batch.sequence == sequence
        });
        let failed = outcomes.get(queue_host).and_then(|o| o.failed.clone());
        drop(pass);
        self.report_outcomes(outcomes).await;
        if !still_waiting {
            return Ok(Vec::new());
        }
        self.work.notify_one();
        let reason = failed.map(|e| e.0).unwrap_or_default();
        Err(StateSyncError::Refused(format!(
            "queue host {queue_host} did not take the report: {reason}"
        )))
    }

    /// One delivery pass over the outbox: each waiting batch is sent, acknowledged when its host
    /// applied it, kept otherwise; a route failing past the window is announced once, and again
    /// when it recovers. The daemon runs a pass on its retry timer and when a peer reconnects.
    pub async fn deliver_pending(&self) -> Result<(), StateSyncError> {
        let pass = self.delivering.lock().await;
        let outcomes = self.send_waiting().await?;
        drop(pass);
        self.report_outcomes(outcomes).await;
        Ok(())
    }

    /// Send every waiting batch, once; the caller holds the delivery lock.
    async fn send_waiting(&self) -> Result<BTreeMap<String, HostOutcome>, StateSyncError> {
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
        Ok(outcomes)
    }

    async fn report_outcomes(&self, outcomes: BTreeMap<String, HostOutcome>) {
        for (host, outcome) in outcomes {
            self.report(host, outcome).await;
        }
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
        let waiting = match &announcement {
            RouteAnnouncement::Failing {
                queue_daemon_instance_id,
                ..
            } => {
                let waiting = self.waiting_for(queue_daemon_instance_id);
                self.told_failing
                    .lock()
                    .unwrap_or_else(|p| p.into_inner())
                    .insert(queue_daemon_instance_id.clone(), waiting.clone());
                waiting
            }
            // The items the failure named are told it is over, though nothing waits any more.
            RouteAnnouncement::Recovered {
                queue_daemon_instance_id,
            } => self
                .told_failing
                .lock()
                .unwrap_or_else(|p| p.into_inner())
                .remove(queue_daemon_instance_id)
                .unwrap_or_default(),
        };
        self.announcer.announce_waiting(announcement, waiting).await;
    }
}

/// What one delivery pass did to one queue host.
#[derive(Default)]
struct HostOutcome {
    delivered: bool,
    /// The last failure of the pass.
    failed: Option<RouteError>,
}
