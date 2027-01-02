//! The `claude-acp`, `codex-acp` and `opencode` workflow backends from their tool definitions:
//! `claude-acp.yaml`'s, `codex-acp.yaml`'s and `opencode.yaml`'s `coding_agent.acp` sections render
//! the agent command, and the hooks adapters they name run around the driver
//! (`#agent-tools 11/12`). The launch itself is rendered by the run's
//! [`AgentFiles`](tddy_coding_agent_specs_api::api::agent_files::AgentFiles); here are the variables
//! that name its binaries.
//!
//! PRD: `docs/ft/coder/changelog/2026-11-04-acp-agents-from-specs.md`.

/// `codex-acp.yaml`'s `binary.env`: the variable that names the `codex-acp` binary.
pub const CODEX_ACP_BINARY_ENV: &str = "TDDY_CODEX_ACP_CLI";

/// `opencode.yaml`'s `binary.env`: the variable that names the OpenCode binary.
pub const OPENCODE_BINARY_ENV: &str = "TDDY_OPENCODE_CLI";
