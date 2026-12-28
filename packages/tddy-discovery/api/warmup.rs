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

/// One agent's warm-up failure — carries everything needed for an actionable message: which
/// agent, its endpoint, its model, and the last error observed before the budget elapsed.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentWarmupError {
    pub agent: String,
    pub base_url: String,
    pub model: String,
    pub last_error: String,
}

impl std::fmt::Display for AgentWarmupError {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        write!(
            f,
            "specialized agent '{}' at {} (model {}) did not become ready: {}",
            self.agent, self.base_url, self.model, self.last_error
        )
    }
}

impl std::error::Error for AgentWarmupError {}

/// The start-time readiness gate: every resolved [`crate::api::agent_def::SpecializedAgentDef`]
/// is woken with a minimal chat-completion probe before a sandbox session launches its in-jail
/// agent CLI, and the start fails hard when one never becomes ready — an unreachable subagent is
/// caught here rather than stalling the session's first `subagent_prompt`.
///
/// A caller runs the gate through this port instead of this crate's implementation, so its edge
/// to it is the interface alone. The probes are the implementation's (`WarmupProbes`), which the
/// composition root injects; a host with none wired starts its agents unwarmed
/// ([`NoAgentWarmup`]).
#[async_trait::async_trait]
pub trait AgentWarmup: Send + Sync {
    /// Warm up every def and return `Ok(())` only once **all** are ready. Returns an
    /// [`AgentWarmupError`] for the first agent that never becomes ready within
    /// `opts.timeout`. An empty `defs` is an immediate `Ok(())` with no HTTP issued.
    async fn warm_up_agents(
        &self,
        defs: &[crate::api::agent_def::SpecializedAgentDef],
        opts: &WarmupOptions,
    ) -> Result<(), AgentWarmupError>;
}

/// The unwired [`AgentWarmup`]: no gate runs, and a start proceeds without waiting. Every real
/// daemon installs the implementation's probes with its `with_agent_warmup`; a host with none
/// (a test fixture) starts sessions whose seeded agent list warms nothing.
pub struct NoAgentWarmup;

#[async_trait::async_trait]
impl AgentWarmup for NoAgentWarmup {
    async fn warm_up_agents(
        &self,
        _defs: &[crate::api::agent_def::SpecializedAgentDef],
        _opts: &WarmupOptions,
    ) -> Result<(), AgentWarmupError> {
        Ok(())
    }
}
