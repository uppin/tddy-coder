//! The freeze watchdog's state machine (`#hard-stop` 4/5): a session whose agent is mid-turn and
//! has been **all quiet** — no hook report, no new PTY output, no CPU time gained by its process
//! tree — for `quiet` is flagged, **once per quiet episode**. Any activity, or a change of phase,
//! re-arms it. A session that is idle (waiting on the operator or a prompt) or gone is never
//! flagged.
//!
//! Pure: the caller gathers each [`Observation`] and passes the instant it was taken at, so tests
//! drive time with explicit instants and no clock. What a verdict leads to — a capture and a
//! notification, never a kill — is the caller's.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-watchdog.md

use std::collections::HashMap;
use std::time::{Duration, Instant};

use crate::idle_transitions::ActivityPhase;

/// What the watchdog sees of one session at one instant.
#[derive(Debug, Clone, PartialEq)]
pub struct Observation {
    /// The phase its last reported status puts it in ([`crate::idle_transitions::phase_of`]).
    pub phase: ActivityPhase,
    /// When its hooks last reported: `.session.yaml`'s `updated_at`, compared for change only.
    pub last_report_at: Option<String>,
    /// How far its main terminal's output has reached (`TerminalCapture::end_offset`).
    pub pty_end_offset: u64,
    /// The CPU time its process tree has used.
    pub tree_cpu_seconds: f64,
    /// When this observation was taken.
    pub at: Instant,
}

/// A session flagged as frozen.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct FreezeVerdict {
    pub session_id: String,
    /// How long it had been all quiet when flagged.
    pub quiet_for: Duration,
}

/// CPU growth within one tick that still reads as quiet: the OS accounts whole wakeups, so a
/// process blocked in `read` still accrues sub-millisecond noise between walks. A thinking agent
/// accrues orders of magnitude more per tick, and the unit tests pin re-arming at half a second —
/// this sits a hundred times above the noise and ten times below that signal.
const CPU_QUIET_EPSILON_SECONDS: f64 = 0.05;

/// Flags sessions quiet mid-turn for longer than its threshold.
pub struct FreezeWatchdog {
    quiet: Duration,
    sessions: HashMap<String, Watched>,
}

/// What the watchdog remembers of one session between observations.
struct Watched {
    last: Observation,
    quiet_since: Instant,
    flagged: bool,
}

impl FreezeWatchdog {
    /// A watchdog flagging a session all quiet mid-turn for `quiet`.
    #[must_use]
    pub fn new(quiet: Duration) -> Self {
        Self {
            quiet,
            sessions: HashMap::new(),
        }
    }

    /// Take `observation` of `session_id`. A verdict when the session has been active and all quiet
    /// for at least the threshold and was not already flagged in this quiet episode; `None`
    /// otherwise. The first observation of a session starts its quiet period.
    pub fn observe(&mut self, session_id: &str, observation: Observation) -> Option<FreezeVerdict> {
        let active = observation.phase == ActivityPhase::Active;
        let watched = self
            .sessions
            .entry(session_id.to_string())
            .or_insert_with(|| Watched {
                last: observation.clone(),
                quiet_since: observation.at,
                flagged: false,
            });
        // Any change of phase, report or PTY offset, or CPU growth past the accounting noise,
        // starts a new quiet period: only an unchanged mid-turn observation can age into a verdict.
        if watched.last.phase != observation.phase
            || watched.last.last_report_at != observation.last_report_at
            || watched.last.pty_end_offset != observation.pty_end_offset
            || (observation.tree_cpu_seconds - watched.last.tree_cpu_seconds).abs()
                > CPU_QUIET_EPSILON_SECONDS
        {
            watched.quiet_since = observation.at;
            watched.flagged = false;
        }
        watched.last = observation.clone();
        if active
            && !watched.flagged
            && observation
                .at
                .saturating_duration_since(watched.quiet_since)
                >= self.quiet
        {
            watched.flagged = true;
            return Some(FreezeVerdict {
                session_id: session_id.to_string(),
                quiet_for: observation
                    .at
                    .saturating_duration_since(watched.quiet_since),
            });
        }
        None
    }

    /// Forget `session_id`: it is no longer live.
    pub fn forget(&mut self, session_id: &str) {
        self.sessions.remove(session_id);
    }

    /// Every session this watchdog currently watches.
    #[must_use]
    pub fn watched(&self) -> Vec<String> {
        self.sessions.keys().cloned().collect()
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const QUIET: Duration = Duration::from_secs(50 * 60);

    /// An active session's observation at `t0 + after`, reporting at `report`, its terminal at
    /// `offset` and its tree at `cpu` seconds.
    fn active_at(t0: Instant, after: Duration, report: &str, offset: u64, cpu: f64) -> Observation {
        Observation {
            phase: ActivityPhase::Active,
            last_report_at: Some(report.to_string()),
            pty_end_offset: offset,
            tree_cpu_seconds: cpu,
            at: t0 + after,
        }
    }

    fn minutes(n: u64) -> Duration {
        Duration::from_secs(n * 60)
    }

    #[test]
    fn quiet_for_less_than_the_threshold_is_not_flagged() {
        // Given an active session observed unchanged for 49 minutes
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(0), "r1", 10, 1.0)),
            None
        );

        // Then it is not flagged
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(49), "r1", 10, 1.0)),
            None
        );
    }

    #[test]
    fn quiet_for_the_threshold_is_flagged_once() {
        // Given an active session observed unchanged for 50 minutes, then 51
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        watchdog.observe("s", active_at(t0, minutes(0), "r1", 10, 1.0));

        // Then it is flagged at 50, and not again in the same quiet episode
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(50), "r1", 10, 1.0)),
            Some(FreezeVerdict {
                session_id: "s".to_string(),
                quiet_for: minutes(50),
            })
        );
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(51), "r1", 10, 1.0)),
            None
        );
    }

    #[test]
    fn a_hook_report_pty_output_or_cpu_growth_restarts_the_quiet_period() {
        // Given three active sessions, each showing one kind of activity at minute 30
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        for s in ["report", "output", "cpu"] {
            watchdog.observe(s, active_at(t0, minutes(0), "r1", 10, 1.0));
        }
        watchdog.observe("report", active_at(t0, minutes(30), "r2", 10, 1.0));
        watchdog.observe("output", active_at(t0, minutes(30), "r1", 11, 1.0));
        watchdog.observe("cpu", active_at(t0, minutes(30), "r1", 10, 1.5));

        // Then none is flagged at minute 60: each has been quiet only 30 minutes
        assert_eq!(
            watchdog.observe("report", active_at(t0, minutes(60), "r2", 10, 1.0)),
            None
        );
        assert_eq!(
            watchdog.observe("output", active_at(t0, minutes(60), "r1", 11, 1.0)),
            None
        );
        assert_eq!(
            watchdog.observe("cpu", active_at(t0, minutes(60), "r1", 10, 1.5)),
            None
        );
    }

    #[test]
    fn an_idle_or_gone_session_is_never_flagged() {
        // Given a session waiting for the operator, and one whose agent ended, both unchanged for
        // two hours
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        for (s, phase) in [
            ("waiting", ActivityPhase::Idle),
            ("ended", ActivityPhase::Gone),
        ] {
            for after in [minutes(0), minutes(120)] {
                let observation = Observation {
                    phase,
                    ..active_at(t0, after, "r1", 10, 1.0)
                };

                // Then neither is ever flagged
                assert_eq!(watchdog.observe(s, observation), None, "{s}");
            }
        }
    }

    #[test]
    fn after_a_verdict_activity_re_arms_the_watchdog() {
        // Given a session flagged at minute 50, which then reports at minute 55
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        watchdog.observe("s", active_at(t0, minutes(0), "r1", 10, 1.0));
        assert!(watchdog
            .observe("s", active_at(t0, minutes(50), "r1", 10, 1.0))
            .is_some());
        watchdog.observe("s", active_at(t0, minutes(55), "r2", 10, 1.0));

        // Then it is flagged again once quiet for another 50 minutes
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(104), "r2", 10, 1.0)),
            None
        );
        assert!(watchdog
            .observe("s", active_at(t0, minutes(105), "r2", 10, 1.0))
            .is_some());
    }

    #[test]
    fn a_session_that_turns_active_starts_its_quiet_period_then() {
        // Given a session idle for an hour, which then turns active
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        let idle = Observation {
            phase: ActivityPhase::Idle,
            ..active_at(t0, minutes(0), "r1", 10, 1.0)
        };
        watchdog.observe("s", idle);
        watchdog.observe("s", active_at(t0, minutes(60), "r1", 10, 1.0));

        // Then it is not flagged 10 minutes into its turn
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(70), "r1", 10, 1.0)),
            None
        );
    }

    #[test]
    fn a_forgotten_session_starts_over() {
        // Given a session quiet for 40 minutes, then forgotten and seen again
        let t0 = Instant::now();
        let mut watchdog = FreezeWatchdog::new(QUIET);
        watchdog.observe("s", active_at(t0, minutes(0), "r1", 10, 1.0));
        watchdog.observe("s", active_at(t0, minutes(40), "r1", 10, 1.0));
        watchdog.forget("s");
        watchdog.observe("s", active_at(t0, minutes(41), "r1", 10, 1.0));

        // Then its quiet period starts over
        assert_eq!(
            watchdog.observe("s", active_at(t0, minutes(60), "r1", 10, 1.0)),
            None
        );
    }
}
