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

use std::sync::Arc;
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

/// What a loop's watchdog knows: events delivered, events taken, and the event in hand.
pub struct LoopWatchdog {
    _private: (),
}

/// Marks an event in hand; dropping it marks the event done.
pub struct BusyGuard {
    _watchdog: Arc<LoopWatchdog>,
}

impl LoopWatchdog {
    /// Mark the event just taken from the watched receiver as in hand, until the guard drops.
    pub fn begin(self: &Arc<Self>, event_kind: &'static str) -> BusyGuard {
        // TODO(serve-loop): implement
        let _ = event_kind;
        unimplemented!("TODO(serve-loop): LoopWatchdog::begin")
    }
}

/// Watch the loop that reads `events`: returns the receiver the loop reads instead (fed by a
/// counting pump) and the loop's watchdog, whose ticker calls `report` once for each event held
/// longer than `stall_after`.
pub fn watch_loop<T: Send + 'static>(
    loop_name: &'static str,
    events: mpsc::UnboundedReceiver<T>,
    stall_after: Duration,
    report: impl Fn(LoopStall) + Send + Sync + 'static,
) -> (mpsc::UnboundedReceiver<T>, Arc<LoopWatchdog>) {
    // TODO(serve-loop): implement
    let _ = (loop_name, events, stall_after, report);
    unimplemented!("TODO(serve-loop): watch_loop")
}

/// The report a production loop gives: a warning naming the loop, the event and the backlog.
pub fn log_stall(stall: LoopStall) {
    // TODO(serve-loop): implement
    let _ = stall;
    unimplemented!("TODO(serve-loop): log_stall")
}
