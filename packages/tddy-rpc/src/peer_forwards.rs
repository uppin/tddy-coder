use std::collections::HashMap;
use std::future::Future;
use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::Arc;
use tokio::sync::Mutex;
use tokio::task::JoinHandle;

/// Unique within one engine: a forward's identity cannot be its request id, because ids are only
/// unique per peer and a peer may reuse one for a later call.
type ForwardId = u64;

/// A forward in flight: its `service/method` label and its task.
type Forward = (String, JoinHandle<()>);

/// The background forwards each peer currently has in flight, so all of a peer's forwards can be
/// torn down together once that peer is gone.
#[derive(Default)]
pub(crate) struct PeerForwards {
    next_id: AtomicU64,
    pub(crate) by_peer: Mutex<HashMap<String, HashMap<ForwardId, Forward>>>,
}

impl PeerForwards {
    /// Spawn `forward` attributed to `peer` and remember it, under `label` (its `service/method`),
    /// until it either finishes on its own or is taken by [`Self::detach`].
    ///
    /// The handle is registered while the registry is locked, and the task needs that same lock to
    /// deregister itself — so a forward that finishes immediately cannot deregister before it is
    /// registered, which would leave its handle behind forever.
    pub(crate) async fn spawn(
        self: &Arc<Self>,
        peer: String,
        label: String,
        in_flight_limit: &tddy_limits::LimitHandle,
        forward: impl Future<Output = ()> + Send + 'static,
    ) {
        let in_flight = in_flight_limit.enter();
        let forward_id = self.next_id.fetch_add(1, Ordering::Relaxed);
        let mut by_peer = self.by_peer.lock().await;
        let registry = self.clone();
        let forward_peer = peer.clone();
        let handle = tokio::spawn(async move {
            let _in_flight = in_flight;
            forward.await;
            registry.forget(&forward_peer, forward_id).await;
        });
        by_peer
            .entry(peer)
            .or_default()
            .insert(forward_id, (label, handle));
    }

    /// Forget a forward that finished on its own, so a long-lived peer's registry doesn't grow with
    /// one handle per completed call.
    async fn forget(&self, peer: &str, forward_id: ForwardId) {
        let mut by_peer = self.by_peer.lock().await;
        let Some(forwards) = by_peer.get_mut(peer) else {
            return;
        };
        forwards.remove(&forward_id);
        if forwards.is_empty() {
            by_peer.remove(peer);
        }
    }

    /// Take every forward of `peer` out of the registry and hand them back, each with its label.
    /// Awaits nothing but the registry lock, so a caller on a serve loop can use it; ending the
    /// forwards is the caller's to do, off the loop.
    pub(crate) async fn detach(&self, peer: &str) -> Vec<(String, JoinHandle<()>)> {
        self.by_peer
            .lock()
            .await
            .remove(peer)
            .into_iter()
            .flatten()
            .map(|(_, forward)| forward)
            .collect()
    }
}
