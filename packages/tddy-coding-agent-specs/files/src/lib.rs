//! The coding-agent spec files, embedded (`#agent-tools`).
//!
//! Every `specs/*.yaml` tool file as an [`include_str!`] constant, the base agent-env set beside
//! it, the tool-name lists a Claude launch pairs with them, and the terminal key-name table an
//! agent's `turn_input.submit_key` is checked against. Text and tables only: this crate reads and
//! writes nothing, and depends on nothing — the spec machinery that parses these files stays in
//! `tddy-coding-agent-specs`, which re-exports the spec files and tool names.
//!
//! A caller that may not depend on the spec crate — its codec pulls the deep modules in — takes
//! the files and the tool names from this crate directly.

/// `specs/antigravity.yaml`, embedded.
pub const ANTIGRAVITY_SPEC_YAML: &str = include_str!("../specs/antigravity.yaml");

/// `specs/claude.yaml`, embedded.
pub const CLAUDE_SPEC_YAML: &str = include_str!("../specs/claude.yaml");

/// `specs/cursor.yaml` (`#agent-tools 7/12`), embedded.
pub const CURSOR_SPEC_YAML: &str = include_str!("../specs/cursor.yaml");

/// `specs/opencode.yaml` (`#agent-tools 8/12`), embedded.
pub const OPENCODE_SPEC_YAML: &str = include_str!("../specs/opencode.yaml");

/// `specs/muse.yaml` (`#agent-tools 8/12`), embedded.
pub const MUSE_SPEC_YAML: &str = include_str!("../specs/muse.yaml");

/// `specs/warp.yaml` (`#agent-tools 8/12`), embedded.
pub const WARP_SPEC_YAML: &str = include_str!("../specs/warp.yaml");

/// `specs/codex.yaml` (`#agent-tools 9/12`), embedded.
pub const CODEX_SPEC_YAML: &str = include_str!("../specs/codex.yaml");

/// `specs/oz.yaml` (`#agent-tools 9/12`), embedded.
pub const OZ_SPEC_YAML: &str = include_str!("../specs/oz.yaml");

/// `specs/claude-acp.yaml` (`#agent-tools 11/12`), embedded.
pub const CLAUDE_ACP_SPEC_YAML: &str = include_str!("../specs/claude-acp.yaml");

/// `specs/codex-acp.yaml` (`#agent-tools 11/12`), embedded.
pub const CODEX_ACP_SPEC_YAML: &str = include_str!("../specs/codex-acp.yaml");

/// `specs/agent-env.yaml`, embedded: the approved base set of every coding agent's process
/// environment (developer, 2026-11-06).
pub const AGENT_ENV_BASE_YAML: &str = include_str!("../specs/agent-env.yaml");

/// The path [`AGENT_ENV_BASE_YAML`] is reported under.
pub const AGENT_ENV_BASE_EMBEDDED_PATH: &str =
    "packages/tddy-coding-agent-specs/specs/agent-env.yaml";

pub mod claude_tools;
pub mod terminal_keys;
