//! How a follower of a file on a Coder target paces its polls and reopens: backing off while the
//! target cannot be reached, parking for the long cap when it will not answer for hours (stopped,
//! signed out, mismatched CLI) and saying why once, and back to its base rate when it answers.

use std::time::Duration;

use tddy_agent_launch::follow_pacing::{
    FollowOutcome, FollowPacing, PacingStep, PARKED_FOLLOWERS_LIMIT, PARK_CAP,
};
use tddy_limits::LimitRegistry;
use tddy_remote_shell::UnreachableKind;

const BLIP: FollowOutcome = FollowOutcome::Unreachable(UnreachableKind::Transport);
const STOPPED: FollowOutcome = FollowOutcome::Unreachable(UnreachableKind::WorkspaceStopped);

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn delays_after(pacing: &mut FollowPacing, outcomes: &[FollowOutcome]) -> Vec<Duration> {
    outcomes.iter().map(|o| pacing.after(*o).delay).collect()
}

fn parked(limits: &LimitRegistry) -> u64 {
    limits
        .readings()
        .into_iter()
        .find(|r| r.name == PARKED_FOLLOWERS_LIMIT)
        .map_or(0, |r| r.depth)
}

#[test]
fn a_transcript_follower_backs_off_while_its_target_is_unreachable() {
    // Given a polling follower
    let mut pacing = FollowPacing::polling();

    // When four polls in a row cannot reach the target
    let delays = delays_after(&mut pacing, &[BLIP, BLIP, BLIP, BLIP]);

    // Then
    assert_eq!(delays, vec![ms(1_000), ms(2_000), ms(4_000), ms(8_000)]);
}

#[test]
fn a_transcript_follower_whose_workspace_is_stopped_waits_its_park_cap_between_probes() {
    // Given
    let mut pacing = FollowPacing::polling();

    // When
    let delays = delays_after(&mut pacing, &[STOPPED, STOPPED]);

    // Then
    assert_eq!(delays, vec![PARK_CAP, PARK_CAP]);
}

#[test]
fn a_follower_says_why_it_parked_once_per_transition() {
    // Given
    let mut pacing = FollowPacing::streaming();

    // When it parks twice on a stopped workspace, recovers, and parks again
    let logs: Vec<bool> = [STOPPED, STOPPED, FollowOutcome::Delivered, STOPPED]
        .into_iter()
        .map(|o| pacing.after(o).log.is_some())
        .collect();

    // Then
    assert_eq!(logs, vec![true, false, true, true]);
}

#[test]
fn a_follower_resumes_at_its_base_rate_when_the_target_answers() {
    // Given a follower that backed off
    let mut pacing = FollowPacing::polling();
    let _ = delays_after(&mut pacing, &[BLIP, BLIP, BLIP]);

    // When
    let step = pacing.after(FollowOutcome::Delivered);

    // Then
    assert_eq!(step.delay, ms(500));
}

#[test]
fn a_quiet_poll_keeps_the_base_rate() {
    // Given
    let mut pacing = FollowPacing::polling();

    // When the target answers and nothing is new
    let step = pacing.after(FollowOutcome::Quiet);

    // Then
    assert_eq!(
        step,
        PacingStep {
            delay: ms(500),
            log: None
        }
    );
}

#[test]
fn parked_followers_are_counted_on_the_parked_followers_limit() {
    // Given two followers counting into one registry
    let limits = LimitRegistry::new();
    let mut parked_one = FollowPacing::polling().with_limits(&limits);
    let mut answering = FollowPacing::polling().with_limits(&limits);

    // When one parks on a stopped workspace and the other's target answers
    let _ = parked_one.after(STOPPED);
    let _ = answering.after(FollowOutcome::Quiet);

    // Then
    assert_eq!(parked(&limits), 1);
}
