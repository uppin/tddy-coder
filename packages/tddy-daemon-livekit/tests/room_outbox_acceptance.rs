//! The session rooms' broadcast outbox: a stalled room delays only itself, a room keeps only its
//! newest unsent roster, and a room that goes away drops what it had not sent.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_daemon_livekit::room_outbox::{OutboxPublisher, RoomOutbox, ROOM_OUTBOX_LIMIT};
use tddy_limits::LimitRegistry;
use tokio::sync::Semaphore;

/// A room's publisher that publishes only as fast as the test lets it, recording what it sent.
struct ARoomPublisher {
    gate: Semaphore,
    started: Semaphore,
    sent: Mutex<Vec<String>>,
    sent_signal: tokio::sync::Notify,
}

impl ARoomPublisher {
    fn stalled() -> Arc<Self> {
        Arc::new(Self {
            gate: Semaphore::new(0),
            started: Semaphore::new(0),
            sent: Mutex::new(Vec::new()),
            sent_signal: tokio::sync::Notify::new(),
        })
    }
    fn open() -> Arc<Self> {
        let publisher = Self::stalled();
        publisher.gate.add_permits(1_000);
        publisher
    }
    fn let_through(&self, frames: usize) {
        self.gate.add_permits(frames);
    }
    fn sent(&self) -> Vec<String> {
        self.sent.lock().unwrap().clone()
    }
    async fn has_sent(&self, count: usize) -> bool {
        tokio::time::timeout(Duration::from_secs(1), async {
            while self.sent().len() < count {
                self.sent_signal.notified().await;
            }
        })
        .await
        .is_ok()
    }
}

#[async_trait::async_trait]
impl OutboxPublisher for ARoomPublisher {
    async fn publish(&self, payload: &[u8]) -> Result<(), String> {
        self.started.add_permits(1);
        self.gate
            .acquire()
            .await
            .map_err(|e| e.to_string())?
            .forget();
        self.sent
            .lock()
            .unwrap()
            .push(String::from_utf8_lossy(payload).to_string());
        self.sent_signal.notify_waiters();
        Ok(())
    }
}

fn an_outbox() -> RoomOutbox {
    RoomOutbox::new(tokio::runtime::Handle::current())
}

fn roster(version: u32) -> Vec<u8> {
    format!("roster-v{version}").into_bytes()
}

/// Wait until `room`'s first frame is in flight (its publish is parked on the gate).
async fn in_flight(room: &ARoomPublisher) {
    tokio::time::timeout(Duration::from_secs(1), room.started.acquire())
        .await
        .expect("the room's first roster is published within 1s")
        .expect("the start signal stays open")
        .forget();
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_stalled_room_does_not_delay_another_room_s_broadcast() {
    // Given a room whose publisher is stuck
    let outbox = an_outbox();
    let stuck = ARoomPublisher::stalled();
    let healthy = ARoomPublisher::open();
    outbox.offer("session-stuck", stuck.clone(), roster(1));

    // When another room broadcasts
    outbox.offer("session-healthy", healthy.clone(), roster(1));

    // Then
    assert!(
        healthy.has_sent(1).await,
        "the healthy room waited behind the stuck one"
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_newer_roster_replaces_an_unsent_one_in_a_stalled_room() {
    // Given a stalled room with one roster in flight
    let outbox = an_outbox();
    let room = ARoomPublisher::stalled();
    outbox.offer("session-1", room.clone(), roster(1));
    in_flight(&room).await;

    // When two newer rosters are offered before it recovers
    outbox.offer("session-1", room.clone(), roster(2));
    outbox.offer("session-1", room.clone(), roster(3));
    room.let_through(10);

    // Then
    assert!(room.has_sent(2).await);
    assert_eq!(
        room.sent(),
        vec!["roster-v1".to_string(), "roster-v3".to_string()]
    );
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn a_deregistered_room_s_unsent_broadcasts_are_dropped() {
    // Given a stalled room with one roster in flight and one waiting
    let outbox = an_outbox();
    let room = ARoomPublisher::stalled();
    outbox.offer("session-1", room.clone(), roster(1));
    in_flight(&room).await;
    outbox.offer("session-1", room.clone(), roster(2));

    // When the room stops being hosted, then its publisher recovers
    outbox.deregister("session-1");
    room.let_through(10);
    let _ = room.has_sent(2).await;

    // Then
    assert_eq!(room.sent(), vec!["roster-v1".to_string()]);
}

#[tokio::test(flavor = "multi_thread", worker_threads = 2)]
async fn outbox_depth_and_coalesced_frames_read_on_the_room_outbox_limit() {
    // Given an outbox counting into its own registry, and a stalled room
    let limits = LimitRegistry::new();
    let outbox = RoomOutbox::with_limits(tokio::runtime::Handle::current(), &limits);
    let room = ARoomPublisher::stalled();
    outbox.offer("session-1", room.clone(), roster(1));
    in_flight(&room).await;

    // When two more rosters are offered while the first is in flight
    outbox.offer("session-1", room.clone(), roster(2));
    outbox.offer("session-1", room.clone(), roster(3));

    // Then — one room holds an unsent roster, one roster was replaced unsent
    let reading = limits
        .readings()
        .into_iter()
        .find(|r| r.name == ROOM_OUTBOX_LIMIT)
        .expect("the outbox's limit is registered");
    assert_eq!((reading.depth, reading.dropped_total), (1, 1));
    room.let_through(10);
}
