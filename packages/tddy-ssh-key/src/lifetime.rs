//! How long a key loaded into an ssh-agent stays there (`ssh-add -t`).

use std::time::Duration;

/// How long a key tddy loads stays in the agent before the agent forgets it.
///
/// Operator decision (2026-12-09): configurable, eight hours by default. The daemon's config reads
/// it as plain seconds (`ssh_keys.agent_lifetime_seconds`), and what an unset value means is
/// decided here.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct KeyLifetime(Duration);

impl KeyLifetime {
    /// Eight hours: a working day, after which the operator is asked again.
    pub const DEFAULT: Duration = Duration::from_secs(8 * 60 * 60);

    /// A lifetime of exactly `duration`.
    #[must_use]
    pub fn of(duration: Duration) -> Self {
        // TODO(agent-key-loader): implement
        let _ = duration;
        todo!("agent-key-loader: KeyLifetime::of")
    }

    /// The lifetime the daemon's config names: `seconds` as given, or [`Self::DEFAULT`] when the
    /// setting is absent.
    #[must_use]
    pub fn from_config_seconds(seconds: Option<u64>) -> Self {
        // TODO(agent-key-loader): implement
        let _ = seconds;
        todo!("agent-key-loader: KeyLifetime::from_config_seconds")
    }

    /// The whole seconds `ssh-add -t` is given.
    #[must_use]
    pub fn as_ssh_add_seconds(&self) -> u64 {
        // TODO(agent-key-loader): implement
        todo!("agent-key-loader: KeyLifetime::as_ssh_add_seconds")
    }
}

impl Default for KeyLifetime {
    fn default() -> Self {
        Self(Self::DEFAULT)
    }
}
