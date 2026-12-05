//! The discovery loop's 500 ms sync tick.

use std::time::Duration;

/// The discovery loop's 500 ms sync tick.
///
/// A tick whose branch was held up — the same branch awaits `set_metadata`, up to the SDK's 5 s
/// request timeout — must be followed by **one** sync, not by every tick it missed replayed back to
/// back: the 2026-12-04 Desktop log showed 100–364 "synced" lines inside single seconds.
pub(crate) fn sync_tick() -> tokio::time::Interval {
    let mut tick = tokio::time::interval(Duration::from_millis(500));
    tick.set_missed_tick_behavior(tokio::time::MissedTickBehavior::Skip);
    tick
}

#[cfg(test)]
mod sync_tick_tests {
    use super::sync_tick;
    use futures_util::FutureExt as _;
    use std::time::Duration;

    /// How many ticks are ready at once, without time moving on.
    async fn ticks_ready_now(tick: &mut tokio::time::Interval) -> usize {
        let mut ready = 0;
        while tick.tick().now_or_never().is_some() {
            ready += 1;
        }
        ready
    }

    #[tokio::test(start_paused = true)]
    async fn a_six_second_stall_is_followed_by_one_sync_not_twelve() {
        // Given a running sync tick
        let mut tick = sync_tick();
        tick.tick().await;

        // When its branch is held up for six seconds (a `set_metadata` that timed out)
        tokio::time::advance(Duration::from_secs(6)).await;

        // Then
        assert_eq!(ticks_ready_now(&mut tick).await, 1);
    }
}
