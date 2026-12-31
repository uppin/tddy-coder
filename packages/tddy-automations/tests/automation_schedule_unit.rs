//! When a time trigger runs next (`#automations` 2/4): an interval counted from when it was set, a
//! cron expression at its next match in the host's local time zone, and the triggers that are
//! refused because they could never run.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-engine-schedules.md

use chrono::{Local, TimeZone};
use pretty_assertions::assert_eq;
use rstest::rstest;
use tddy_automations::api::error::AutomationError;
use tddy_automations::schedule::{next_run_after, validate_trigger};
use tddy_automations::Trigger;

const MINUTE_MS: u64 = 60_000;

/// `y-m-d h:m` in the host's local time zone, as unix milliseconds.
fn local(y: i32, m: u32, d: u32, h: u32, min: u32) -> u64 {
    let at = Local
        .with_ymd_and_hms(y, m, d, h, min, 0)
        .single()
        .expect("an unambiguous local time");
    u64::try_from(at.timestamp_millis()).expect("after the epoch")
}

fn every(secs: u64) -> Trigger {
    Trigger::Interval { every_secs: secs }
}

fn cron(expression: &str) -> Trigger {
    Trigger::Cron {
        expression: expression.to_string(),
    }
}

#[test]
fn an_interval_runs_one_period_after_it_was_set() {
    // Given
    let set_at = 1_796_000_000_000;

    // When
    let next = next_run_after(&every(1_800), set_at, set_at).expect("an interval runs");

    // Then
    assert_eq!(next, set_at + 30 * MINUTE_MS);
}

#[test]
fn an_interval_runs_every_period_from_its_anchor() {
    // Given an interval set at `set_at`, asked just after its second run
    let set_at = 1_796_000_000_000;
    let just_after_the_second = set_at + 60 * MINUTE_MS + 1;

    // When
    let next =
        next_run_after(&every(1_800), just_after_the_second, set_at).expect("an interval runs");

    // Then it runs at its third period, not 30 minutes from now
    assert_eq!(next, set_at + 90 * MINUTE_MS);
}

#[test]
fn an_interval_asked_long_after_skips_the_runs_it_missed() {
    // Given an hourly interval asked ten and a half hours after it was set
    let set_at = 1_796_000_000_000;
    let much_later = set_at + 630 * MINUTE_MS;

    // When
    let next = next_run_after(&every(3_600), much_later, set_at).expect("an interval runs");

    // Then the next is the eleventh hour — the ten it missed are not caught up
    assert_eq!(next, set_at + 660 * MINUTE_MS);
}

#[test]
fn a_weekday_morning_cron_runs_next_on_the_next_weekday_at_nine_local() {
    // Given Friday 2026-12-04 at 10:00 local, past Friday's 09:00
    let friday_ten = local(2026, 12, 4, 10, 0);

    // When
    let next =
        next_run_after(&cron("0 9 * * 1-5"), friday_ten, friday_ten).expect("the expression runs");

    // Then Monday 2026-12-07 at 09:00 local
    assert_eq!(next, local(2026, 12, 7, 9, 0));
}

#[test]
fn a_cron_due_later_today_runs_today() {
    // Given Wednesday 2026-12-02 at 08:59 local
    let before_nine = local(2026, 12, 2, 8, 59);

    // When
    let next = next_run_after(&cron("0 9 * * 1-5"), before_nine, before_nine)
        .expect("the expression runs");

    // Then today at 09:00
    assert_eq!(next, local(2026, 12, 2, 9, 0));
}

#[test]
fn a_cron_asked_exactly_at_a_match_runs_at_the_following_one() {
    // Given exactly 09:00 on a weekday
    let nine = local(2026, 12, 2, 9, 0);

    // When
    let next = next_run_after(&cron("0 9 * * 1-5"), nine, nine).expect("the expression runs");

    // Then strictly after: Thursday 09:00
    assert_eq!(next, local(2026, 12, 3, 9, 0));
}

#[rstest]
#[case::a_word("every morning")]
#[case::six_fields("0 0 9 * * 1-5")]
#[case::out_of_range("0 25 * * *")]
#[case::empty("")]
fn an_unparsable_cron_expression_is_refused_naming_it(#[case] expression: &str) {
    // When
    let refused = validate_trigger(&cron(expression));

    // Then
    let Err(AutomationError::InvalidTrigger(why)) = refused else {
        panic!("{expression:?} is refused as a trigger, got {refused:?}");
    };
    assert!(
        why.contains(expression),
        "the refusal names {expression:?}: {why}"
    );
}

#[rstest]
#[case::below_a_minute(59, "60")]
#[case::zero(0, "60")]
#[case::above_a_week(604_801, "604800")]
fn an_interval_below_a_minute_or_above_a_week_is_refused(
    #[case] every_secs: u64,
    #[case] names_the_bound: &str,
) {
    // When
    let refused = validate_trigger(&every(every_secs));

    // Then
    let Err(AutomationError::InvalidTrigger(why)) = refused else {
        panic!("every {every_secs}s is refused as a trigger, got {refused:?}");
    };
    assert!(
        why.contains(names_the_bound),
        "the refusal names {names_the_bound}: {why}"
    );
}

#[rstest]
#[case::a_minute(every(60))]
#[case::a_week(every(604_800))]
#[case::weekday_mornings(cron("0 9 * * 1-5"))]
#[case::every_five_minutes(cron("*/5 * * * *"))]
fn a_trigger_within_bounds_is_accepted(#[case] trigger: Trigger) {
    // When
    let accepted = validate_trigger(&trigger);

    // Then
    assert_eq!(accepted, Ok(()));
}
