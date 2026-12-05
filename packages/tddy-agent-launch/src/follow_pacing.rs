//! How long a follower of a file on a target waits before its next poll or reopen.
//!
//! The transcript follower used to poll every 500 ms whatever happened — an unreachable Coder target
//! cost one `coder ssh` every half second, silently, for as long as the session lived. A stopped
//! workspace, an expired Coder session or a mismatched CLI will not answer for hours: a follower
//! seeing one of those [terminal](tddy_remote_shell::UnreachableKind::is_terminal) kinds waits its
//! park cap between probes and says why once. Parked followers are counted on
//! [`PARKED_FOLLOWERS_LIMIT`].

use std::time::Duration;

use tddy_remote_shell::UnreachableKind;

/// The limit parked followers are counted under.
pub const PARKED_FOLLOWERS_LIMIT: &str = "coder.parked_followers";

/// How long a follower parked on a terminal kind waits between probes.
pub const PARK_CAP: Duration = Duration::from_secs(600);

/// What one poll or reopen found.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum FollowOutcome {
    /// New bytes were delivered.
    Delivered,
    /// The target answered and nothing was new.
    Quiet,
    /// The target could not be reached.
    Unreachable(UnreachableKind),
}

/// The next wait, and a line to log when the follower's state changed (once per transition).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct PacingStep {
    pub delay: Duration,
    pub log: Option<String>,
}

/// One follower's pacing.
#[derive(Debug)]
pub struct FollowPacing {
    base: Duration,
    max: Duration,
    limit: tddy_limits::LimitHandle,
    backoff: tddy_limits::Backoff,
    parked_on: Option<UnreachableKind>,
    guard: Option<tddy_limits::InFlight>,
}

impl FollowPacing {
    /// A polling follower (an agent's transcript): 500 ms while the target answers, backing off to
    /// 30 s while it cannot be reached.
    #[must_use]
    pub fn polling() -> Self {
        Self::new(Duration::from_millis(500), Duration::from_secs(30))
    }

    /// A streaming follower (a hook log): reopens after 200 ms, backing off to 30 s.
    #[must_use]
    pub fn streaming() -> Self {
        Self::new(Duration::from_millis(200), Duration::from_secs(30))
    }

    fn new(base: Duration, max: Duration) -> Self {
        Self {
            base,
            max,
            limit: process_parked_limit(),
            backoff: tddy_limits::Backoff::new(base * 2, max),
            parked_on: None,
            guard: None,
        }
    }

    /// Count parking into `limits` instead of the process registry.
    #[must_use]
    pub fn with_limits(mut self, limits: &tddy_limits::LimitRegistry) -> Self {
        self.limit = limits.register(parked_limit_spec());
        self
    }

    /// The wait after `outcome`.
    pub fn after(&mut self, outcome: FollowOutcome) -> PacingStep {
        match outcome {
            FollowOutcome::Delivered | FollowOutcome::Quiet => {
                let was_parked = self.parked_on.is_some();
                self.backoff.reset();
                self.parked_on = None;
                self.guard = None;
                PacingStep {
                    delay: self.base,
                    log: was_parked.then(|| "target answers again".to_string()),
                }
            }
            FollowOutcome::Unreachable(kind) if kind.is_terminal() => {
                if self.parked_on == Some(kind) {
                    PacingStep {
                        delay: PARK_CAP,
                        log: None,
                    }
                } else {
                    self.parked_on = Some(kind);
                    self.guard = Some(self.limit.enter());
                    PacingStep {
                        delay: PARK_CAP,
                        log: Some(format!(
                            "target {}: waiting {PARK_CAP:?} between probes",
                            kind.as_str()
                        )),
                    }
                }
            }
            FollowOutcome::Unreachable(_) => PacingStep {
                delay: self.backoff.next_delay().unwrap_or(self.max),
                log: None,
            },
        }
    }
}

fn parked_limit_spec() -> tddy_limits::LimitSpec {
    tddy_limits::LimitSpec::new(PARKED_FOLLOWERS_LIMIT, tddy_limits::LimitKind::Breaker)
}

fn process_parked_limit() -> tddy_limits::LimitHandle {
    static LIMIT: std::sync::OnceLock<tddy_limits::LimitHandle> = std::sync::OnceLock::new();
    LIMIT
        .get_or_init(|| tddy_limits::LimitRegistry::process().register(parked_limit_spec()))
        .clone()
}
