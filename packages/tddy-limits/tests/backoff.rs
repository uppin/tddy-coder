//! The shared retry-delay policy.

use std::time::Duration;
use tddy_limits::Backoff;

fn ms(millis: u64) -> Duration {
    Duration::from_millis(millis)
}

fn the_next_delays(backoff: &mut Backoff, count: usize) -> Vec<Option<Duration>> {
    (0..count).map(|_| backoff.next_delay()).collect()
}

#[test]
fn backoff_doubles_from_its_initial_delay_up_to_its_cap() {
    // Given
    let mut backoff = Backoff::new(ms(500), ms(3_000));

    // When
    let delays = the_next_delays(&mut backoff, 5);

    // Then
    assert_eq!(
        delays,
        vec![
            Some(ms(500)),
            Some(ms(1_000)),
            Some(ms(2_000)),
            Some(ms(3_000)),
            Some(ms(3_000))
        ]
    );
    assert_eq!(backoff.attempts(), 5);
}

#[test]
fn a_reset_backoff_starts_again_from_its_initial_delay() {
    // Given a backoff that has climbed
    let mut backoff = Backoff::new(ms(200), ms(30_000));
    let _ = the_next_delays(&mut backoff, 4);

    // When the retried work succeeds
    backoff.reset();

    // Then
    assert_eq!(
        (backoff.next_delay(), backoff.attempts()),
        (Some(ms(200)), 1)
    );
}

#[test]
fn a_budgeted_backoff_is_exhausted_after_its_attempts() {
    // Given
    let mut backoff = Backoff::new(ms(100), ms(1_000)).with_budget(3);

    // When
    let delays = the_next_delays(&mut backoff, 4);

    // Then
    assert_eq!(
        delays,
        vec![Some(ms(100)), Some(ms(200)), Some(ms(400)), None]
    );
}

#[test]
fn a_tripling_backoff_multiplies_by_its_factor() {
    // Given
    let mut backoff = Backoff::new(ms(10), ms(1_000)).with_factor(3);

    // When
    let delays = the_next_delays(&mut backoff, 3);

    // Then
    assert_eq!(delays, vec![Some(ms(10)), Some(ms(30)), Some(ms(90))]);
}
