//! `session_stop:` — how long a stopped session's agent is given to exit on SIGTERM before it is
//! killed (`#hard-stop` 1/5).
//!
//! Every per-session stop (Terminate, `SignalSession`, the `TerminateSession` tool, Close, Delete,
//! project delete) runs as a `terminate_session` task that sends SIGTERM, waits [`grace`], then
//! SIGKILLs an agent still running. The stop answers once the agent is gone, so a caller that
//! waits for that answer — a forwarded call, the web client — waits [`stop_answer_deadline`].
//!
//! [`grace`]: SessionStopConfig::grace
//! [`stop_answer_deadline`]: SessionStopConfig::stop_answer_deadline
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-terminate-task.md

use std::time::Duration;

/// The grace when the YAML sets none: about fifteen times what a healthy agent needs (a
/// cursor-agent honours SIGTERM in ~2 s even under memory pressure, 2026-12-06).
pub const DEFAULT_STOP_GRACE_SECS: u64 = 30;

/// What a caller waiting for a stop's answer allows beyond the grace: the SIGKILL, the reap and
/// the answer's own trip.
pub const STOP_ANSWER_SLACK: Duration = Duration::from_secs(10);

/// The capture budget when the YAML sets none (`#hard-stop` 2/5): what an agent still running at
/// the end of its grace is given to be captured in, before it is SIGKILLed.
pub const DEFAULT_CAPTURE_BUDGET_SECS: u64 = 10;

fn default_grace_secs() -> u64 {
    DEFAULT_STOP_GRACE_SECS
}

fn default_capture_budget_secs() -> u64 {
    DEFAULT_CAPTURE_BUDGET_SECS
}

/// `session_stop:` in the daemon YAML.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct SessionStopConfig {
    /// Seconds a stopped agent is given to exit after SIGTERM before it is SIGKILLed.
    #[serde(default = "default_grace_secs")]
    pub grace_secs: u64,
    /// Seconds an agent still running when its grace runs out is given to be captured in, before
    /// it is SIGKILLed (`#hard-stop` 2/5). A stop's worst case is the grace plus this.
    #[serde(default = "default_capture_budget_secs")]
    pub capture_budget_secs: u64,
}

impl Default for SessionStopConfig {
    fn default() -> Self {
        Self {
            grace_secs: default_grace_secs(),
            capture_budget_secs: default_capture_budget_secs(),
        }
    }
}

impl SessionStopConfig {
    /// How long a stopped agent is given after SIGTERM.
    #[must_use]
    pub fn grace(&self) -> Duration {
        Duration::from_secs(self.grace_secs)
    }

    /// How long an agent still running when its grace runs out is given to be captured in.
    #[must_use]
    pub fn capture_budget(&self) -> Duration {
        Duration::from_secs(self.capture_budget_secs)
    }

    /// How long a caller waits for a stop's answer: the grace, then the capture budget, then
    /// [`STOP_ANSWER_SLACK`]. A forwarded `SignalSession` or `TerminateSession` call uses this
    /// instead of the 30 s `PEER_FORWARD_TIMEOUT`, which a 30 s grace would otherwise always
    /// outlast.
    #[must_use]
    pub fn stop_answer_deadline(&self) -> Duration {
        self.grace() + self.capture_budget() + STOP_ANSWER_SLACK
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_daemon_config_without_session_stop_gives_a_stopped_agent_thirty_seconds() {
        // Given a daemon YAML that says nothing about stopping sessions
        let config: crate::config::DaemonConfig = serde_yaml::from_str("{}\n").expect("yaml");

        // Then a stopped agent is given thirty seconds
        assert_eq!(config.session_stop.grace(), Duration::from_secs(30));
    }

    #[test]
    fn the_grace_is_read_from_session_stop_grace_secs() {
        // Given a daemon YAML that sets the grace
        let config: crate::config::DaemonConfig =
            serde_yaml::from_str("session_stop:\n  grace_secs: 7\n").expect("yaml");

        // Then that is the grace
        assert_eq!(config.session_stop.grace(), Duration::from_secs(7));
    }

    #[test]
    fn a_stops_answer_is_waited_for_the_grace_plus_the_slack() {
        // Given a 30 s grace
        let stop = SessionStopConfig {
            grace_secs: 30,
            ..SessionStopConfig::default()
        };

        // Then a caller waits for the grace, the capture budget and the slack — never only
        // the grace, which an agent killed at its end would always outlast
        assert_eq!(
            stop.stop_answer_deadline(),
            Duration::from_secs(30) + Duration::from_secs(10) + STOP_ANSWER_SLACK
        );
    }

    #[test]
    fn a_daemon_config_without_session_stop_gives_a_capture_ten_seconds() {
        // Given a daemon YAML that says nothing about stopping sessions
        let config: crate::config::DaemonConfig = serde_yaml::from_str("{}\n").expect("yaml");

        // Then a capture before the kill is given ten seconds
        assert_eq!(
            config.session_stop.capture_budget(),
            Duration::from_secs(10)
        );
    }
}
