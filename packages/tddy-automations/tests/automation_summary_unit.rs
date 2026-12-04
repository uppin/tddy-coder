//! How a trigger and an action read to the operator, in one line (`#automations` 4/4): the Work
//! queue pane shows the daemon's wording as it is.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-02-automations-web-list.md

use pretty_assertions::assert_eq;
use rstest::rstest;
use tddy_automations::{Action, Trigger};

const MAIN: &str = "01900000-0000-7000-8000-AABB00000901";

#[rstest]
#[case::half_an_hour(Trigger::Interval { every_secs: 1_800 }, "every 30 min")]
#[case::a_minute(Trigger::Interval { every_secs: 60 }, "every 1 min")]
#[case::two_hours(Trigger::Interval { every_secs: 7_200 }, "every 2 h")]
#[case::ninety_seconds(Trigger::Interval { every_secs: 90 }, "every 90 s")]
#[case::a_cron(
    Trigger::Cron { expression: "0 9 * * 1-5".to_string() },
    "cron 0 9 * * 1-5"
)]
#[case::an_idle_delay(
    Trigger::Event {
        kinds: vec!["became_idle".to_string()],
        session_ids: vec![MAIN.to_string()],
        delay_secs: 600,
        cancel_on: None,
    },
    "on became_idle of 01900000 + 10 min"
)]
#[case::two_kinds_at_once(
    Trigger::Event {
        kinds: vec!["turn_finished".to_string(), "ended".to_string()],
        session_ids: vec![MAIN.to_string()],
        delay_secs: 0,
        cancel_on: None,
    },
    "on turn_finished or ended of 01900000"
)]
fn every_trigger_reads_as_one_line(#[case] trigger: Trigger, #[case] expected: &str) {
    // When
    let line = trigger.summary();

    // Then
    assert_eq!(line, expected);
}

#[rstest]
#[case::a_turn(
    Action::SendTurn { session_id: MAIN.to_string(), text: "review open PRs".to_string() },
    "send a turn to 01900000"
)]
#[case::a_message(
    Action::PostMessage { session_id: MAIN.to_string(), text: "status?".to_string() },
    "post a message to 01900000"
)]
#[case::a_stop(Action::StopSession { session_id: MAIN.to_string() }, "stop 01900000")]
#[case::a_resume(
    Action::ResumeSession { session_id: MAIN.to_string(), text: None },
    "resume 01900000"
)]
fn every_action_names_its_target(#[case] action: Action, #[case] expected: &str) {
    // When
    let line = action.summary();

    // Then
    assert_eq!(line, expected);
}
