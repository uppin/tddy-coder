//! A watchdog for an event loop that must keep reading (`#deaf-peer` 2/5).
//!
//! 2026-12-12 the daemon's RPC participant sat inside one event — a departed peer's teardown — for
//! the rest of the process's life while the room went on delivering frames nobody read, and nothing
//! said so. [`watch_loop`] puts a counting pump between the event source and the loop, so it knows
//! how many events were delivered and how many the loop has taken; the loop marks each event it
//! handles with [`LoopWatchdog::begin`]; and a ticker reports — once per stall — an event held
//! longer than the threshold, naming it and the events queued behind it.
//!
//! A quiet loop is not a stalled one: with no event in hand nothing is reported, however long the
//! source stays silent.

use std::sync::atomic::{AtomicU64, Ordering};
use std::sync::{Arc, Mutex, MutexGuard};
use std::time::Duration;

use tokio::sync::mpsc;

/// How long the RPC serve loop may hold one event before the watchdog reports it.
pub const SERVE_LOOP_STALL_AFTER: Duration = Duration::from_secs(10);

/// One event held past the threshold.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct LoopStall {
    /// The loop, as named to [`watch_loop`].
    pub loop_name: &'static str,
    /// The kind of event the loop is holding, as named to [`LoopWatchdog::begin`].
    pub event_kind: &'static str,
    /// How long it has held it.
    pub busy_for: Duration,
    /// Events delivered by the source that the loop has not taken yet.
    pub queued_behind: u64,
}

/// The event a loop holds, since when, and whether its stall was already reported.
struct EventInHand {
    since: tokio::time::Instant,
    kind: &'static str,
    reported: bool,
}

/// What a loop's watchdog knows: events delivered, events taken, and the event in hand.
pub struct LoopWatchdog {
    delivered: AtomicU64,
    taken: AtomicU64,
    in_hand: Mutex<Option<EventInHand>>,
}

/// Marks an event in hand; dropping it marks the event done.
pub struct BusyGuard {
    watchdog: Arc<LoopWatchdog>,
}

impl Drop for BusyGuard {
    fn drop(&mut self) {
        *self.watchdog.in_hand() = None;
    }
}

impl LoopWatchdog {
    fn in_hand(&self) -> MutexGuard<'_, Option<EventInHand>> {
        // The state is plain data a panicking holder cannot leave half-written.
        self.in_hand.lock().unwrap_or_else(|e| e.into_inner())
    }

    /// Mark the event just taken from the watched receiver as in hand, until the guard drops.
    pub fn begin(self: &Arc<Self>, event_kind: &'static str) -> BusyGuard {
        self.taken.fetch_add(1, Ordering::SeqCst);
        *self.in_hand() = Some(EventInHand {
            since: tokio::time::Instant::now(),
            kind: event_kind,
            reported: false,
        });
        BusyGuard {
            watchdog: self.clone(),
        }
    }

    /// The stall to report now, if the event in hand has been held `stall_after` and was not yet
    /// reported; marks it reported so one held event is reported once.
    fn take_stall(&self, loop_name: &'static str, stall_after: Duration) -> Option<LoopStall> {
        let mut in_hand = self.in_hand();
        let held = in_hand.as_mut()?;
        let busy_for = held.since.elapsed();
        if held.reported || busy_for < stall_after {
            return None;
        }
        held.reported = true;
        let delivered = self.delivered.load(Ordering::SeqCst);
        let taken = self.taken.load(Ordering::SeqCst);
        Some(LoopStall {
            loop_name,
            event_kind: held.kind,
            busy_for,
            queued_behind: delivered.saturating_sub(taken),
        })
    }
}

/// Watch the loop that reads `events`: returns the receiver the loop reads instead (fed by a
/// counting pump) and the loop's watchdog, whose ticker calls `report` once for each event held
/// longer than `stall_after`.
///
/// The pump ends when the source closes or the returned receiver is dropped; the ticker ends once
/// the watchdog and every guard of it are dropped.
pub fn watch_loop<T: Send + 'static>(
    loop_name: &'static str,
    mut events: mpsc::UnboundedReceiver<T>,
    stall_after: Duration,
    report: impl Fn(LoopStall) + Send + Sync + 'static,
) -> (mpsc::UnboundedReceiver<T>, Arc<LoopWatchdog>) {
    let watchdog = Arc::new(LoopWatchdog {
        delivered: AtomicU64::new(0),
        taken: AtomicU64::new(0),
        in_hand: Mutex::new(None),
    });
    let (to_loop, from_pump) = mpsc::unbounded_channel();

    let counted = Arc::downgrade(&watchdog);
    tokio::spawn(async move {
        while let Some(event) = events.recv().await {
            let Some(watchdog) = counted.upgrade() else {
                break;
            };
            watchdog.delivered.fetch_add(1, Ordering::SeqCst);
            if to_loop.send(event).is_err() {
                break;
            }
        }
    });

    let watched = Arc::downgrade(&watchdog);
    tokio::spawn(async move {
        let mut ticks = tokio::time::interval((stall_after / 2).max(Duration::from_millis(1)));
        loop {
            ticks.tick().await;
            let Some(watchdog) = watched.upgrade() else {
                break;
            };
            if let Some(stall) = watchdog.take_stall(loop_name, stall_after) {
                report(stall);
            }
        }
    });

    (from_pump, watchdog)
}

/// The report a production loop gives: a warning naming the loop, the event and the backlog.
pub fn log_stall(stall: LoopStall) {
    log::warn!(
        "[{}] loop has held one {} event for {:?}; {} event(s) are waiting behind it",
        stall.loop_name,
        stall.event_kind,
        stall.busy_for,
        stall.queued_behind
    );
}
