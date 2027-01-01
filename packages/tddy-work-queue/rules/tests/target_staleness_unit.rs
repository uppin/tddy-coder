//! When a Coder-target session's event feed counts as stalled (`#queue-truth` 5/12).

use pretty_assertions::assert_eq;
use tddy_work_queue_rules::target_staleness::{
    stalled_text, FeedChange, FeedObservation, FeedWatch,
};

const START: u64 = 1_798_800_000_000;

fn behind() -> FeedObservation {
    FeedObservation::Read {
        log_size: 4096,
        follower_offset: 1024,
    }
}

fn caught_up() -> FeedObservation {
    FeedObservation::Read {
        log_size: 4096,
        follower_offset: 4096,
    }
}

fn failed(reason: &str) -> FeedObservation {
    FeedObservation::ReadFailed {
        reason: reason.to_string(),
    }
}

#[test]
fn a_follower_behind_for_exactly_a_minute_is_not_yet_stalled() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &behind());

    assert_eq!(feed.observe(START + 60_000, &behind()), None);
}

#[test]
fn a_follower_behind_for_over_a_minute_is_stalled_once_since_it_fell_behind() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &behind());

    let first = feed.observe(START + 61_000, &behind());
    let second = feed.observe(START + 90_000, &behind());

    assert_eq!(
        first,
        Some(FeedChange::Stalled {
            since_unix_ms: START,
            reason: "the follower has read 1024 of the hook log's 4096 bytes".to_string()
        })
    );
    assert_eq!(second, None);
}

#[test]
fn a_follower_that_catches_up_before_the_minute_never_stalls() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &behind());
    feed.observe(START + 30_000, &caught_up());

    assert_eq!(feed.observe(START + 61_000, &behind()), None);
}

#[test]
fn a_caught_up_read_ends_a_stall_once() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &behind());
    feed.observe(START + 61_000, &behind());

    let recovered = feed.observe(START + 70_000, &caught_up());
    let again = feed.observe(START + 80_000, &caught_up());

    assert_eq!((recovered, again), (Some(FeedChange::Recovered), None));
}

#[test]
fn reads_failing_for_over_two_minutes_are_a_stall_naming_the_error() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &failed("timed out"));

    assert_eq!(feed.observe(START + 120_000, &failed("timed out")), None);
    assert_eq!(
        feed.observe(START + 121_000, &failed("timed out")),
        Some(FeedChange::Stalled {
            since_unix_ms: START,
            reason: "timed out".to_string()
        })
    );
}

#[test]
fn a_failed_read_does_not_end_a_stall() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &behind());
    feed.observe(START + 61_000, &behind());

    assert_eq!(feed.observe(START + 70_000, &failed("timed out")), None);
}

#[test]
fn a_successful_read_resets_the_failure_clock() {
    let mut feed = FeedWatch::default();
    feed.observe(START, &failed("timed out"));
    feed.observe(START + 100_000, &caught_up());
    feed.observe(START + 110_000, &failed("timed out"));

    assert_eq!(feed.observe(START + 200_000, &failed("timed out")), None);
}

#[test]
fn the_stall_text_names_the_minute_in_utc() {
    // 2027-01-01 08:58 UTC
    assert_eq!(
        stalled_text(1_798_793_880_000),
        "events stalled since 08:58 UTC"
    );
}
