//! Writing item state to a queue wherever it is held (`#queue-truth` 4/12): through this daemon's
//! door when the queue is here, else into the outbox and on to the queue's host.

use std::collections::BTreeMap;
use std::sync::{Arc, Mutex};

use tddy_changeset_api::api::changeset::QueueChange;
use tddy_work_queue_rules::item_signals::SignalWrite;
use tddy_work_queue_rules::sync_retry::RouteHealth;

use super::outbox::SyncOutbox;
use crate::api::state_sync::{
    QueueHostRoute, QueueStateSync, RouteAnnouncer, RoutedItemRef, StateSyncError,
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
        // TODO(cross-host-sync): implement
        let _ = (
            &self.local,
            &self.outbox,
            &self.this_daemon_instance_id,
            item,
            writes,
            source,
        );
        Ok(Vec::new())
    }

    /// One delivery pass over the outbox: each waiting batch is sent, acknowledged when its host
    /// applied it, kept otherwise; a route failing past the window is announced once, and again
    /// when it recovers. The daemon runs a pass on its retry timer and when a peer reconnects.
    pub async fn deliver_pending(&self) -> Result<(), StateSyncError> {
        // TODO(cross-host-sync): implement
        let _ = (&self.route, &self.announcer, &self.clock, &self.health);
        Ok(())
    }
}
