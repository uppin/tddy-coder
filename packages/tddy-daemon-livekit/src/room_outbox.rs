//! The session rooms' broadcast outbox: one drain per room, and per room only the latest unsent
//! frame.
//!
//! Roster broadcasts used to go through one process-wide unbounded channel drained by one task that
//! awaited each publish in turn. A publisher on a connection that had ended retried every frame for
//! ~15 s, so one stuck room held back every other room's broadcasts while the queue — each item
//! holding its room's publisher — grew without bound. A roster is a snapshot: delivering an older one
//! after a newer one is never useful, so a room keeps at most the newest unsent frame.

use std::collections::HashMap;
use std::sync::{Arc, Mutex};

/// Publishes one room's frames.
#[async_trait::async_trait]
pub trait OutboxPublisher: Send + Sync {
    async fn publish(&self, payload: &[u8]) -> Result<(), String>;
}

/// The limit unsent room frames are counted under (depth = rooms with an unsent frame; dropped =
/// frames replaced by a newer one before they were sent).
pub const ROOM_OUTBOX_LIMIT: &str = "livekit.room_outbox";

/// A frame waiting to be published, with the publisher of its room.
type Queued = (Arc<dyn OutboxPublisher>, Vec<u8>);

/// Every hosted room's outbox.
pub struct RoomOutbox {
    runtime: tokio::runtime::Handle,
    limit: tddy_limits::LimitHandle,
    // TODO(room-outbox): replace with per-room slots and drains.
    queue: Mutex<Option<tokio::sync::mpsc::UnboundedSender<Queued>>>,
    _rooms: Mutex<HashMap<String, ()>>,
}

impl RoomOutbox {
    /// An outbox whose drains run on `runtime`, counted into the process limit registry.
    #[must_use]
    pub fn new(runtime: tokio::runtime::Handle) -> Self {
        Self::with_limits(runtime, &tddy_limits::LimitRegistry::process())
    }

    /// [`Self::new`], counted into `limits`.
    #[must_use]
    pub fn with_limits(
        runtime: tokio::runtime::Handle,
        limits: &tddy_limits::LimitRegistry,
    ) -> Self {
        Self {
            runtime,
            limit: limits.register(tddy_limits::LimitSpec::new(
                ROOM_OUTBOX_LIMIT,
                tddy_limits::LimitKind::Queue,
            )),
            queue: Mutex::new(None),
            _rooms: Mutex::new(HashMap::new()),
        }
    }

    /// Queue `payload` for `room`, to be published through `publisher`. Returns at once.
    pub fn offer(&self, room: &str, publisher: Arc<dyn OutboxPublisher>, payload: Vec<u8>) {
        // TODO(room-outbox): implement — latest-wins slot per room, one drain task per room.
        let _ = (room, &self.limit);
        let mut queue = self.queue.lock().unwrap_or_else(|e| e.into_inner());
        let sender = queue.get_or_insert_with(|| {
            let (tx, mut rx) = tokio::sync::mpsc::unbounded_channel::<Queued>();
            self.runtime.spawn(async move {
                while let Some((publisher, payload)) = rx.recv().await {
                    if let Err(e) = publisher.publish(&payload).await {
                        log::warn!("could not broadcast a session room's roster: {e}");
                    }
                }
            });
            tx
        });
        let _ = sender.send((publisher, payload));
    }

    /// `room` is no longer hosted (closed, or its connection was lost): drop its unsent frame and
    /// its drain, releasing its publisher.
    pub fn deregister(&self, room: &str) {
        // TODO(room-outbox): implement
        let _ = room;
    }
}
