//! The runs a daemon that is asked to stop has to stop first.
//!
//! A run works on a blocking thread, which no shutdown can take away from it: it has to be told. It
//! learns that its own caller has gone when it next has something to say, and a compile check says
//! nothing for as long as it lasts. So a process that is stopping tells every run itself
//! ([`Runs::stop`]), and waits for the applies among them to put back what they wrote.

use tokio_util::sync::CancellationToken;
use tokio_util::task::task_tracker::TaskTrackerToken;
use tokio_util::task::TaskTracker;

/// Every run this process has started, as what it takes to end them.
#[derive(Clone, Default)]
pub(crate) struct Runs {
    stopping: CancellationToken,
    applies: TaskTracker,
}

impl Runs {
    /// The cancellation of one run: fired on its own when its caller goes, and with every other
    /// when this process stops.
    pub(crate) fn cancellation(&self) -> CancellationToken {
        self.stopping.child_token()
    }

    /// Whether this process is stopping, which is then why a cancelled run was.
    pub(crate) fn are_stopping(&self) -> bool {
        self.stopping.is_cancelled()
    }

    /// Held by an apply for as long as it may write, so [`Runs::stop`] waits for it.
    pub(crate) fn applying(&self) -> TaskTrackerToken {
        self.applies.token()
    }

    /// Cancel every run, and return once no apply is writing any more.
    pub(crate) async fn stop(&self) {
        self.stopping.cancel();
        self.applies.close();
        self.applies.wait().await;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[tokio::test]
    async fn stopping_cancels_every_run_and_waits_for_the_apply_to_finish() {
        // Given a run, and an apply that puts its files back once it is cancelled
        let runs = Runs::default();
        let check = runs.cancellation();
        let (apply, writing) = (runs.cancellation(), runs.applying());
        let put_back = tokio::spawn(async move {
            apply.cancelled().await;
            tokio::task::yield_now().await;
            drop(writing);
            "put back"
        });

        // When the process stops its runs
        runs.stop().await;

        // Then the run is cancelled, and the apply had finished
        assert!(check.is_cancelled());
        assert_eq!(put_back.await.expect("the apply ends"), "put back");
    }

    #[test]
    fn a_run_whose_caller_left_stops_no_other() {
        // Given two runs
        let runs = Runs::default();
        let (left, other) = (runs.cancellation(), runs.cancellation());

        // When the caller of one of them goes
        left.cancel();

        // Then the other goes on, and the process is not stopping
        assert!(!other.is_cancelled());
        assert!(!runs.are_stopping());
    }
}
