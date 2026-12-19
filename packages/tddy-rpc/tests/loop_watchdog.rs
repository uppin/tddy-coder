//! A serve loop that stops making progress says so (`#deaf-peer` 2/5).
//!
//! 2026-12-12 the daemon's RPC participant sat inside one event — a departed peer's teardown — for
//! the rest of the process's life, and nothing logged it. The watchdog reports an event held past
//! its threshold, naming the event and how many events wait behind it. Time is paused, so the
//! threshold passes without waiting.

use std::sync::{Arc, Mutex};
use std::time::Duration;

use tddy_rpc::loop_watchdog::{watch_loop, LoopStall};
use tokio::sync::mpsc;

const THE_THRESHOLD: Duration = Duration::from_secs(10);

/// The stalls the watchdog reported, in order.
#[derive(Clone, Default)]
struct Reported(Arc<Mutex<Vec<LoopStall>>>);

impl Reported {
    fn sink(&self) -> impl Fn(LoopStall) + Send + Sync + 'static {
        let reported = self.0.clone();
        move |stall| reported.lock().unwrap().push(stall)
    }

    fn all(&self) -> Vec<LoopStall> {
        self.0.lock().unwrap().clone()
    }
}

#[tokio::test(start_paused = true)]
async fn an_event_held_past_the_stall_threshold_is_reported_with_its_kind_and_backlog() {
    // Given a loop whose room delivered three events
    let reported = Reported::default();
    let (room, delivered) = mpsc::unbounded_channel::<&'static str>();
    let (mut events, watchdog) = watch_loop("rpc-serve", delivered, THE_THRESHOLD, reported.sink());
    for event in ["ParticipantDisconnected", "DataReceived", "DataReceived"] {
        room.send(event).unwrap();
    }

    // When the loop takes the first and is still holding it past the threshold
    let first = events.recv().await.unwrap();
    let _busy = watchdog.begin(first);
    tokio::time::sleep(THE_THRESHOLD + Duration::from_secs(1)).await;

    // Then the stall is reported once, naming the event and the two waiting behind it
    let stalls = reported.all();
    assert_eq!(stalls.len(), 1, "{stalls:?}");
    assert_eq!(stalls[0].loop_name, "rpc-serve");
    assert_eq!(stalls[0].event_kind, "ParticipantDisconnected");
    assert_eq!(stalls[0].queued_behind, 2);
    assert!(stalls[0].busy_for >= THE_THRESHOLD);
}

#[tokio::test(start_paused = true)]
async fn a_loop_that_finishes_each_event_promptly_reports_nothing() {
    // Given a loop working through a steady stream of events
    let reported = Reported::default();
    let (room, delivered) = mpsc::unbounded_channel::<&'static str>();
    let (mut events, watchdog) = watch_loop("rpc-serve", delivered, THE_THRESHOLD, reported.sink());

    // When each event is handled in well under the threshold, for far longer than the threshold
    for _ in 0..30 {
        room.send("DataReceived").unwrap();
        let event = events.recv().await.unwrap();
        let busy = watchdog.begin(event);
        tokio::time::sleep(Duration::from_secs(1)).await;
        drop(busy);
    }

    // Then nothing is reported
    assert!(reported.all().is_empty(), "{:?}", reported.all());
}

#[tokio::test(start_paused = true)]
async fn a_quiet_loop_with_nothing_to_do_reports_nothing() {
    // Given a loop waiting on a room that delivers nothing
    let reported = Reported::default();
    let (_room, delivered) = mpsc::unbounded_channel::<&'static str>();
    let (_events, _watchdog) = watch_loop("rpc-serve", delivered, THE_THRESHOLD, reported.sink());

    // When far longer than the threshold passes
    tokio::time::sleep(THE_THRESHOLD * 6).await;

    // Then a quiet room is not a stalled loop
    assert!(reported.all().is_empty(), "{:?}", reported.all());
}
