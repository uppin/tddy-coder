//! The session rooms' broadcast outbox: one drain per room, and per room only the latest unsent
//! frame.
//!
//! Roster broadcasts used to go through one process-wide unbounded channel drained by one task that
//! awaited each publish in turn. A publisher on a connection that had ended retried every frame for
//! ~15 s, so one stuck room held back every other room's broadcasts while the queue — each item
//! holding its room's publisher — grew without bound. A roster is a snapshot: delivering an older one
//! after a newer one is never useful, so a room keeps at most the newest unsent frame.

use std::collections::HashMap;
use std::sync::{Arc, Mutex, MutexGuard};

use tokio::sync::Notify;
use tokio::task::JoinHandle;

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

/// Lock `mutex`, recovering the guard if a previous holder panicked while holding it.
fn lock<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(|e| e.into_inner())
}

/// One room's slot state, shared between the outbox map and the room's drain task.
struct RoomState {
    /// The newest frame not yet taken by the drain. A frame the drain has taken and is
    /// publishing is not here, so offering while a publish is in flight fills an empty slot.
    latest: Option<Queued>,
    /// Set by deregistration: the drain discards `latest`, finishes any publish already
    /// in flight, and then exits.
    closed: bool,
}

/// The part of a room's slot its drain task works from.
struct RoomShared {
    state: Mutex<RoomState>,
    wake: Notify,
}

/// A hosted room's entry in the outbox map.
struct RoomSlot {
    shared: Arc<RoomShared>,
    /// Dropping this handle detaches the drain rather than aborting it, so deregistration
    /// never interrupts a publish already in flight; the drain exits on its own once it
    /// sees the room is closed.
    drain: JoinHandle<()>,
}

/// Shared outbox state, held by the outbox and by every room's drain task.
struct Inner {
    limit: tddy_limits::LimitHandle,
    rooms: Mutex<HashMap<String, RoomSlot>>,
}

impl Inner {
    /// Count the rooms in `rooms` holding an unsent frame. The caller holds the rooms lock;
    /// `current` names the room whose state lock the caller also holds (so it must not be
    /// locked again), with whether that room currently holds an unsent frame.
    fn waiting_depth(
        rooms: &HashMap<String, RoomSlot>,
        current: Option<(&Arc<RoomShared>, bool)>,
    ) -> u64 {
        rooms
            .values()
            .map(|slot| {
                if let Some((shared, holds_frame)) = current {
                    if Arc::ptr_eq(&slot.shared, shared) {
                        return u64::from(holds_frame);
                    }
                }
                u64::from(lock(&slot.shared.state).latest.is_some())
            })
            .sum()
    }
}

/// Every hosted room's outbox.
pub struct RoomOutbox {
    runtime: tokio::runtime::Handle,
    inner: Arc<Inner>,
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
            inner: Arc::new(Inner {
                limit: limits.register(tddy_limits::LimitSpec::new(
                    ROOM_OUTBOX_LIMIT,
                    tddy_limits::LimitKind::Queue,
                )),
                rooms: Mutex::new(HashMap::new()),
            }),
        }
    }

    /// Queue `payload` for `room`, to be published through `publisher`. Returns at once.
    pub fn offer(&self, room: &str, publisher: Arc<dyn OutboxPublisher>, payload: Vec<u8>) {
        // Lock order: rooms map, then the room's state.
        let mut rooms = lock(&self.inner.rooms);
        let shared = match rooms.get(room) {
            Some(slot) => Arc::clone(&slot.shared),
            None => {
                let shared = Arc::new(RoomShared {
                    state: Mutex::new(RoomState {
                        latest: None,
                        closed: false,
                    }),
                    wake: Notify::new(),
                });
                let drain = self.runtime.spawn(drain_room(
                    Arc::clone(&self.inner),
                    Arc::clone(&shared),
                    room.to_owned(),
                ));
                rooms.insert(
                    room.to_owned(),
                    RoomSlot {
                        shared: Arc::clone(&shared),
                        drain,
                    },
                );
                shared
            }
        };

        let replaced = {
            let mut state = lock(&shared.state);
            if state.latest.is_some() {
                self.inner.limit.record_dropped();
            }
            let replaced = state.latest.replace((publisher, payload));
            let depth = Inner::waiting_depth(&rooms, Some((&shared, true)));
            self.inner.limit.set_depth(depth);
            replaced
        };
        drop(rooms);
        // Drop the replaced frame outside the locks, then wake the drain. `notify_one`
        // stores its permit when the drain is busy publishing, so the wake is not lost.
        drop(replaced);
        shared.wake.notify_one();
    }

    /// `room` is no longer hosted (closed, or its connection was lost): drop its unsent frame and
    /// its drain, releasing its publisher.
    pub fn deregister(&self, room: &str) {
        // Lock order: rooms map, then the room's state.
        let removed = {
            let mut rooms = lock(&self.inner.rooms);
            let Some(slot) = rooms.remove(room) else {
                return;
            };
            let discarded = {
                let mut state = lock(&slot.shared.state);
                state.closed = true;
                state.latest.take()
            };
            let depth = Inner::waiting_depth(&rooms, None);
            self.inner.limit.set_depth(depth);
            (slot, discarded)
        };
        let (slot, discarded) = removed;
        let RoomSlot { shared, drain } = slot;
        // Wake the drain: if it is idle it discards (already done above) and exits; if a
        // publish is in flight the stored permit makes it re-check as soon as the publish
        // completes, at which point it discards any waiting frame and exits. Dropping the
        // slot's publisher `Arc`s releases the room's publisher, and dropping the drain
        // handle detaches — never aborts — the drain.
        shared.wake.notify_one();
        drop(discarded);
        drop(drain);
    }
}

/// Drain one room's slot until the room is deregistered.
///
/// Waits for a frame, takes it out of the slot (so a later offer fills an empty slot and is
/// not counted as replacing it), publishes it outside any lock, and loops. Once the room is
/// closed, any frame still waiting is discarded unsent and the task exits — but a publish
/// already in flight when the room closed is allowed to complete first.
async fn drain_room(inner: Arc<Inner>, shared: Arc<RoomShared>, room: String) {
    loop {
        let frame = loop {
            // Register the wake future before checking the state, so a `notify_one` racing
            // the check is stored as a permit and the await below returns at once.
            let notified = shared.wake.notified();
            tokio::pin!(notified);

            let taken = {
                // Lock order: rooms map, then the room's state. Taking a frame and
                // recomputing the depth under both locks keeps the depth exact.
                let rooms = lock(&inner.rooms);
                let mut state = lock(&shared.state);
                if state.closed {
                    let discarded = state.latest.take();
                    let depth = Inner::waiting_depth(&rooms, Some((&shared, false)));
                    inner.limit.set_depth(depth);
                    drop(state);
                    drop(rooms);
                    drop(discarded);
                    return;
                }
                match state.latest.take() {
                    Some(frame) => {
                        let depth = Inner::waiting_depth(&rooms, Some((&shared, false)));
                        inner.limit.set_depth(depth);
                        Some(frame)
                    }
                    None => None,
                }
            };
            if let Some(frame) = taken {
                break frame;
            }
            notified.await;
        };

        let (publisher, payload) = frame;
        if let Err(e) = publisher.publish(&payload).await {
            log::warn!("could not broadcast a session room's roster for room {room}: {e}");
        }
    }
}
