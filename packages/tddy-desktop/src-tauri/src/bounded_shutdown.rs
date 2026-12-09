//! Quitting Tddy Desktop runs the daemon's shutdown on the main (UI) thread, so it must be bounded:
//! a wedged blocking pool held the 2026-11-26 quit for 7 minutes ("Application not responding").
//! Past the deadline the process exits anyway; tmux-run agents outlive it by design and the next
//! start re-attaches them.

use std::future::Future;
use std::time::Duration;

/// How a bounded shutdown ended.
#[derive(Debug, PartialEq, Eq)]
pub(crate) enum ShutdownOutcome {
    Finished,
    GaveUpAfter(Duration),
}

/// How long a quit waits for the daemon's children: `kill_all`'s 5 s SIGKILL grace plus slack.
pub(crate) const QUIT_DEADLINE: Duration = Duration::from_secs(10);

/// What a quit allows past its agents' worst case: `kill_all`, the jails and the reaping.
#[allow(dead_code)] // TODO(shutdown-tasks): used by quit_deadline once stop_daemon calls it.
pub(crate) const QUIT_SLACK: Duration = Duration::from_secs(10);

/// How long a quit waits for the daemon's children once every agent is stopped through a
/// termination task (`#hard-stop` 3/5): the worst case of one — the grace, then a capture of an
/// agent still running — plus [`QUIT_SLACK`]. The terminations run concurrently, so N frozen agents
/// cost one grace, not N. Replaces [`QUIT_DEADLINE`] in `stop_daemon`.
#[allow(dead_code)] // TODO(shutdown-tasks): stop_daemon calls it in place of QUIT_DEADLINE.
pub(crate) fn quit_deadline(stop: &tddy_daemon_kernel::config::SessionStopConfig) -> Duration {
    // TODO(shutdown-tasks): implement — grace + capture budget + QUIT_SLACK.
    let _ = stop;
    todo!("quit_deadline")
}

/// Drive `shut_down` for at most `deadline`.
pub(crate) async fn shut_down_within(
    deadline: Duration,
    shut_down: impl Future<Output = ()>,
) -> ShutdownOutcome {
    match tokio::time::timeout(deadline, shut_down).await {
        Ok(()) => ShutdownOutcome::Finished,
        Err(_) => ShutdownOutcome::GaveUpAfter(deadline),
    }
}

#[cfg(test)]
mod tests {
    use super::{quit_deadline, shut_down_within, ShutdownOutcome, QUIT_SLACK};
    use std::time::{Duration, Instant};

    #[test]
    fn the_quit_deadline_is_the_grace_plus_the_capture_budget_plus_slack() {
        // Given a 30 s grace and a 10 s capture budget
        let stop = tddy_daemon_kernel::config::SessionStopConfig {
            grace_secs: 30,
            capture_budget_secs: 10,
        };

        // Then a quit waits for both, and the slack
        assert_eq!(
            quit_deadline(&stop),
            Duration::from_secs(30) + Duration::from_secs(10) + QUIT_SLACK
        );
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_shutdown_that_never_finishes_is_given_up_at_its_deadline() {
        // Given a shutdown waiting on work that never completes
        let wedged = std::future::pending::<()>();

        // When
        let started = Instant::now();
        let outcome = shut_down_within(Duration::from_millis(200), wedged).await;

        // Then
        assert_eq!(
            outcome,
            ShutdownOutcome::GaveUpAfter(Duration::from_millis(200))
        );
        assert!(started.elapsed() < Duration::from_secs(2));
    }

    #[tokio::test(flavor = "multi_thread", worker_threads = 2)]
    async fn a_shutdown_that_finishes_in_time_reports_finished() {
        // Given
        let quick = async {};

        // When
        let outcome = shut_down_within(Duration::from_secs(5), quick).await;

        // Then
        assert_eq!(outcome, ShutdownOutcome::Finished);
    }
}
