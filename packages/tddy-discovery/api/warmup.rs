//! Start-time readiness gate for specialized subagents (see
//! docs/ft/coder/1-WIP/PRD-2026-07-12-specialized-agent-warmup-gate.md).
//!
//! [`WarmupOptions`] is the gate's tunable timing: production uses its default (120s budget, to
//! match the sandbox-ready timeout) and tests inject sub-second values so the suite stays fast.
//! The probes that read it — and the failure they report — are the implementation's
//! (`warm_up_agents`, `AgentWarmupError`).

use std::time::Duration;

/// Tunable timing for the warm-up gate. Production uses [`WarmupOptions::default`] (120s budget, to
/// match the sandbox-ready timeout); tests inject sub-second values so the suite stays fast.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WarmupOptions {
    /// Total time budget to get a single agent ready before giving up.
    pub timeout: Duration,
    /// Wait between transient-failure retries.
    pub retry_interval: Duration,
    /// Per-probe HTTP timeout (a cold model load must fit within this).
    pub request_timeout: Duration,
}

impl Default for WarmupOptions {
    fn default() -> Self {
        Self {
            timeout: Duration::from_secs(120),
            retry_interval: Duration::from_secs(1),
            request_timeout: Duration::from_secs(120),
        }
    }
}
