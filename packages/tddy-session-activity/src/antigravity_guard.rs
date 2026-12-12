//! Pure `PreToolUse` orchestrator guard policy for Antigravity CLI (`agy`) sessions.
//!
//! Blocks native search, filesystem, subagent, swarm, and foreign MCP tools while allowing
//! `tddy-tools` MCP calls and read-only MCP schema-cache lookups under
//! `~/.gemini/antigravity-cli/mcp/tddy-tools/`.

use std::path::Path;

/// Outcome of evaluating an Antigravity `PreToolUse` payload in orchestrator mode.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum AntigravityGuardDecision {
    Allow,
    Deny { reason: String },
}

/// Evaluate `stdin_json` against `agy`'s orchestrator guard policy.
#[must_use]
pub fn evaluate_antigravity_orchestrator_guard(
    _stdin_json: &str,
    _mcp_cache_dir: Option<&Path>,
) -> AntigravityGuardDecision {
    // TODO(n4): implement
    AntigravityGuardDecision::Allow
}
