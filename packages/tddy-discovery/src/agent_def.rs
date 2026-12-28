//! Specialized subagent definitions — YAML files under `<tddyhome>/agents/*.yaml` (see
//! docs/ft/coder/specialized-subagents.md). A `SpecializedAgentDef` is the single source of truth
//! consumed by the MCP subagent registry (`crate::subagent::SubagentRegistry::from_defs`), the
//! standalone `tddy-sandbox-app` CLI, and the `tddy-coder` workflow backend
//! (`create_workflow_backend`) — one config surface rather than one per agent-shaped feature.
//!
//! The definition values and the parsing of text already read live in the crate's interface
//! ([`crate::api::agent_def`]), re-exported here; the directory reading is this module's.

use std::path::Path;

pub use crate::api::agent_def::{
    read_agent_def_document, AgentDefDocument, SpecializedAgentDef, SubagentTool,
};

/// Parse every `*.yaml` file in `dir` into a [`SpecializedAgentDef`]. A malformed file (invalid
/// YAML, missing required fields, or an unrecognized `tools` entry) is skipped — logged, not a
/// panic and not a silent empty result for the whole directory. A missing `dir` yields an empty
/// list (not an error) — a fresh `<tddyhome>` with no user-defined agents is the common case.
pub fn load_agent_defs_on(fs: &dyn tddy_fs_contract::Fs, dir: &Path) -> Vec<SpecializedAgentDef> {
    let entries = match fs.read_dir(dir) {
        Ok(entries) => entries,
        Err(_) => return Vec::new(),
    };

    let mut defs = Vec::new();
    for path in entries {
        if path.extension().and_then(|e| e.to_str()) != Some("yaml") {
            continue;
        }
        let contents = match fs.read_to_string(&path) {
            Ok(contents) => contents,
            Err(e) => {
                log::warn!("agent_def: failed to read {}: {e}", path.display());
                continue;
            }
        };
        match read_agent_def_document(&contents) {
            AgentDefDocument::Def(def) => defs.push(*def),
            AgentDefDocument::HarnessProfile => {
                log::debug!("agent_def: {} is a harness profile", path.display());
            }
            AgentDefDocument::Malformed(e) => {
                log::warn!("agent_def: failed to parse {}: {e}", path.display());
            }
        }
    }
    defs
}

/// The full resolved set of specialized agent defs: exactly what `dir` holds, and nothing else.
/// There is no builtin to merge with — every agent comes from a def source an operator wrote (see
/// docs/ft/daemon/session-agent-roster.md § Removing the hardcoded agents), so a host with no defs
/// offers no agents rather than one nobody configured.
pub fn resolve_agent_defs(fs: &dyn tddy_fs_contract::Fs, dir: &Path) -> Vec<SpecializedAgentDef> {
    load_agent_defs_on(fs, dir)
}
