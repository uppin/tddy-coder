//! `freeze_watchdog:` — when a running session that has gone quiet is captured (`#hard-stop` 4/5).
//!
//! A session mid-turn with no hook report, no PTY output and no CPU growth for `quiet_minutes` is
//! captured once and the operator told. The watchdog never kills.
//!
//! PRD: docs/ft/daemon/1-WIP/PRD-2026-12-09-hard-stop-freeze-watchdog.md

use std::time::Duration;

/// The quiet period when the YAML sets none (operator, 2026-12-09).
pub const DEFAULT_QUIET_MINUTES: u64 = 50;

/// How often the daemon checks its sessions.
pub const FREEZE_WATCHDOG_TICK: Duration = Duration::from_secs(60);

fn default_enabled() -> bool {
    true
}

fn default_quiet_minutes() -> u64 {
    DEFAULT_QUIET_MINUTES
}

/// `freeze_watchdog:` in the daemon YAML.
#[derive(Debug, Clone, PartialEq, Eq, serde::Deserialize, serde::Serialize)]
#[serde(deny_unknown_fields)]
pub struct FreezeWatchdogConfig {
    /// Whether the daemon runs the watchdog at all.
    #[serde(default = "default_enabled")]
    pub enabled: bool,
    /// Minutes a session must be all quiet mid-turn before it is captured.
    #[serde(default = "default_quiet_minutes")]
    pub quiet_minutes: u64,
}

impl Default for FreezeWatchdogConfig {
    fn default() -> Self {
        Self {
            enabled: default_enabled(),
            quiet_minutes: default_quiet_minutes(),
        }
    }
}

impl FreezeWatchdogConfig {
    /// The quiet period.
    #[must_use]
    pub fn quiet(&self) -> Duration {
        // TODO(freeze-watchdog): implement — quiet_minutes as a Duration.
        todo!("FreezeWatchdogConfig::quiet")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_daemon_config_without_freeze_watchdog_watches_for_fifty_quiet_minutes() {
        // Given a daemon YAML that says nothing about the watchdog
        let config: crate::config::DaemonConfig = serde_yaml::from_str("{}\n").expect("yaml");

        // Then the watchdog runs, and flags fifty quiet minutes
        assert!(config.freeze_watchdog.enabled);
        assert_eq!(config.freeze_watchdog.quiet(), Duration::from_secs(50 * 60));
    }

    #[test]
    fn the_watchdog_can_be_turned_off() {
        // Given a daemon YAML that turns it off
        let config: crate::config::DaemonConfig =
            serde_yaml::from_str("freeze_watchdog:\n  enabled: false\n").expect("yaml");

        // Then it is off
        assert!(!config.freeze_watchdog.enabled);
    }
}
