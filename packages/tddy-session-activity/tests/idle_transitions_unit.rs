//! The line between a session's agent being **active** (mid-turn) and **idle**, and the transition a
//! reported status makes across it (`#automations` 1/4).
//!
//! PRD: docs/ft/daemon/project-concept.md § Session idle and active events

use pretty_assertions::assert_eq;
use rstest::rstest;
use tddy_session_activity::idle_transitions::{
    phase_of, transition, ActivityPhase, IdleTransition,
};

#[rstest]
#[case::mid_turn("Running", ActivityPhase::Active)]
#[case::running_a_tool("ExecutingTool", ActivityPhase::Active)]
#[case::just_started("Started", ActivityPhase::Idle)]
#[case::waiting_for_input("WaitingForInput", ActivityPhase::Idle)]
#[case::turn_done("Done", ActivityPhase::Idle)]
#[case::agent_gone("Ended", ActivityPhase::Gone)]
fn a_phase_is_active_only_while_mid_turn(#[case] status: &str, #[case] expected: ActivityPhase) {
    // When
    let phase = phase_of(Some(status));

    // Then
    assert_eq!(phase, expected);
}

#[test]
fn a_session_that_never_reported_is_idle() {
    // When
    let phase = phase_of(None);

    // Then
    assert_eq!(phase, ActivityPhase::Idle);
}

#[rstest]
// Coming up: nothing reported yet, or the agent had ended.
#[case::first_start(None, "Started", Some(IdleTransition::BecameIdle))]
#[case::restart_after_an_end(Some("Ended"), "Started", Some(IdleTransition::BecameIdle))]
#[case::first_report_is_a_turn(None, "Running", Some(IdleTransition::BecameActive))]
#[case::first_report_is_done(None, "Done", Some(IdleTransition::BecameIdle))]
#[case::first_report_is_an_end(None, "Ended", None)]
// From idle.
#[case::a_prompt_starts_a_turn(Some("Done"), "Running", Some(IdleTransition::BecameActive))]
#[case::a_tool_after_waiting(
    Some("WaitingForInput"),
    "ExecutingTool",
    Some(IdleTransition::BecameActive)
)]
#[case::started_then_running(Some("Started"), "Running", Some(IdleTransition::BecameActive))]
#[case::done_then_waiting(Some("Done"), "WaitingForInput", None)]
#[case::waiting_then_started(Some("WaitingForInput"), "Started", None)]
#[case::idle_then_ended(Some("Done"), "Ended", None)]
// From active.
#[case::a_turn_ends(Some("Running"), "Done", Some(IdleTransition::BecameIdle))]
#[case::a_prompt_mid_tool(
    Some("ExecutingTool"),
    "WaitingForInput",
    Some(IdleTransition::BecameIdle)
)]
#[case::cleared_mid_turn(Some("Running"), "Started", Some(IdleTransition::BecameIdle))]
#[case::a_tool_runs(Some("Running"), "ExecutingTool", None)]
#[case::back_to_the_model(Some("ExecutingTool"), "Running", None)]
#[case::ended_mid_turn(Some("Running"), "Ended", None)]
fn transition_follows_the_active_idle_line(
    #[case] previous: Option<&str>,
    #[case] reported: &str,
    #[case] expected: Option<IdleTransition>,
) {
    // When
    let crossed = transition(previous, reported);

    // Then
    assert_eq!(crossed, expected);
}

#[rstest]
#[case::idle(IdleTransition::BecameIdle, "became_idle")]
#[case::active(IdleTransition::BecameActive, "became_active")]
fn a_transition_is_named_as_its_watch_kind(
    #[case] transition: IdleTransition,
    #[case] expected: &str,
) {
    // When
    let name = transition.watch_kind_name();

    // Then
    assert_eq!(name, expected);
}
