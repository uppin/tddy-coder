//! Specialized subagent definitions — YAML files under `<tddyhome>/agents/*.yaml` (see
//! docs/ft/coder/specialized-subagents.md). A `SpecializedAgentDef` is the single source of truth
//! consumed by the MCP subagent registry, the standalone `tddy-sandbox-app` CLI, and the
//! `tddy-coder` workflow backend — one config surface rather than one per agent-shaped feature.
//!
//! The parsing here is of **text already read**: [`read_agent_def_document`] classifies one YAML
//! document. Reading the directory is the implementation's (`load_agent_defs_on`,
//! `resolve_agent_defs`), which re-exports these at the old paths.

use serde::{Deserialize, Serialize};

/// One bound tool a specialized subagent's internal tool loop may call. The variants are exactly
/// the exec catalog `tddy_tool_engine::tool_catalog()` dispatches, so a subagent declared in YAML
/// and an assistant assembled in the Models & Agents screen speak one tool vocabulary. An
/// unrecognized name in a YAML `tools:` list is a deserialization error (`serde`'s built-in
/// unknown-variant rejection) — not a silently-dropped entry.
///
/// The catalog names are spelled out in [`SubagentTool::catalog_name`] rather than read from
/// `tddy-tool-engine`: this crate deliberately does not depend on it. `tddy-daemon` sees both and
/// cross-checks the two lists (`model_registry_store_unit.rs`).
///
/// The mutating tools (`WRITE`/`STR_REPLACE`/`DELETE`/`SHELL`) only work over a managed
/// [`crate::api::subagent::CodebaseAccess`], where path confinement is enforced host-side by
/// the tool engine; a `Local` subagent gets a typed error (local access has no confinement layer,
/// so unrestricted host writes must not be grantable by a YAML field alone).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "UPPERCASE")]
pub enum SubagentTool {
    Read,
    Glob,
    Grep,
    Write,
    #[serde(rename = "STR_REPLACE")]
    StrReplace,
    Delete,
    Shell,
    Await,
    #[serde(rename = "READ_LINTS")]
    ReadLints,
    #[serde(rename = "SEMANTIC_SEARCH")]
    SemanticSearch,
}

impl SubagentTool {
    /// Whether this tool can change the worktree (vs read-only discovery). `SHELL` counts: a
    /// command it runs is free to write, so it is gated exactly like the file-mutation tools.
    pub fn is_mutating(self) -> bool {
        matches!(
            self,
            SubagentTool::Write
                | SubagentTool::StrReplace
                | SubagentTool::Delete
                | SubagentTool::Shell
        )
    }

    /// This tool's exec-catalog spelling — the name `tddy_tool_engine::tool_catalog()` advertises
    /// and `execute_tool` dispatches on (e.g. `"StrReplace"`, not the YAML `STR_REPLACE`).
    pub fn catalog_name(self) -> &'static str {
        match self {
            SubagentTool::Read => "Read",
            SubagentTool::Glob => "Glob",
            SubagentTool::Grep => "Grep",
            SubagentTool::Write => "Write",
            SubagentTool::StrReplace => "StrReplace",
            SubagentTool::Delete => "Delete",
            SubagentTool::Shell => "Shell",
            SubagentTool::Await => "Await",
            SubagentTool::ReadLints => "ReadLints",
            SubagentTool::SemanticSearch => "SemanticSearch",
        }
    }

    /// Resolve an exec-catalog tool name to its variant. `None` for a name outside the catalog —
    /// the caller decides how to refuse it; nothing is silently dropped here.
    pub fn from_catalog_name(name: &str) -> Option<Self> {
        match name {
            "Read" => Some(SubagentTool::Read),
            "Glob" => Some(SubagentTool::Glob),
            "Grep" => Some(SubagentTool::Grep),
            "Write" => Some(SubagentTool::Write),
            "StrReplace" => Some(SubagentTool::StrReplace),
            "Delete" => Some(SubagentTool::Delete),
            "Shell" => Some(SubagentTool::Shell),
            "Await" => Some(SubagentTool::Await),
            "ReadLints" => Some(SubagentTool::ReadLints),
            "SemanticSearch" => Some(SubagentTool::SemanticSearch),
            _ => None,
        }
    }
}

fn default_tools() -> Vec<SubagentTool> {
    vec![SubagentTool::Read, SubagentTool::Glob, SubagentTool::Grep]
}

fn default_max_turns() -> u32 {
    10
}

/// A specialized subagent's full configuration, loaded from `<tddyhome>/agents/<name>.yaml`.
///
/// [`Debug`] is hand-written rather than derived so [`Self::api_key`] cannot reach a log line: a
/// def is logged whole in several places, and a derived `Debug` would print the credential in
/// every one of them.
#[derive(Clone, PartialEq, Serialize, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SpecializedAgentDef {
    /// Registry key. Conventionally matches the file stem, but the value inside the file is the
    /// source of truth (a file may be renamed without changing what name resolves it).
    pub name: String,
    #[serde(default)]
    pub label: Option<String>,
    pub model: String,
    /// The OpenAI-compatible endpoint every call this agent makes is sent to. Required: a default
    /// would be one host's port surviving in every operator's def, so a file that omits it fails to
    /// load naming the field rather than quietly pointing at an endpoint nobody is serving.
    pub base_url: String,
    /// Bearer token for the endpoint `base_url` names, for a provider that requires one. A local
    /// endpoint (Ollama, vLLM) needs none, and `None` sends no `Authorization` header at all.
    ///
    /// `default` keeps every `<tddyhome>/agents/*.yaml` written before this field existed loadable
    /// under `deny_unknown_fields`; `skip_serializing_if` keeps a def without a credential
    /// serializing to exactly the shape that shipped before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub api_key: Option<String>,
    #[serde(default)]
    pub system_prompt: Option<String>,
    #[serde(default)]
    pub system_prompt_path: Option<std::path::PathBuf>,
    /// How to use this agent — its quirks, its limitations, what it is good at — as the operator
    /// wrote them. For the human operating the agent, never machine context: not injected into
    /// any system prompt and not advertised to a main agent at session open.
    ///
    /// The same serde shape as [`Self::api_key`]: every `*.yaml` written before this field
    /// existed stays loadable under `deny_unknown_fields`, and a def without notes serializes to
    /// exactly the shape that shipped before it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub usage_notes: Option<String>,
    #[serde(default = "default_tools")]
    pub tools: Vec<SubagentTool>,
    #[serde(default = "default_max_turns")]
    pub max_turns: u32,
    /// Main-agent exec-catalog tools this subagent replaces (e.g. "Grep","Glob") — canonical
    /// casing normalized at resolution time (see
    /// `crate::api::subagent::normalize_replaced_tools`), not at load time. Empty = replaces
    /// nothing. NOT the same universe as `tools` above (this subagent's own internal
    /// Read/Glob/Grep loop) — this names *main-agent* exec-catalog tools, a ten-value superset.
    #[serde(default)]
    pub replaces: Vec<String>,
}

/// What a def's credential is shown as wherever a def is printed. The token itself is never
/// rendered — only whether there is one, which is the part a reader is diagnosing.
const REDACTED_API_KEY: &str = "<redacted>";

impl std::fmt::Debug for SpecializedAgentDef {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("SpecializedAgentDef")
            .field("name", &self.name)
            .field("label", &self.label)
            .field("model", &self.model)
            .field("base_url", &self.base_url)
            .field("api_key", &self.api_key.as_ref().map(|_| REDACTED_API_KEY))
            .field("system_prompt", &self.system_prompt)
            .field("system_prompt_path", &self.system_prompt_path)
            .field("usage_notes", &self.usage_notes)
            .field("tools", &self.tools)
            .field("max_turns", &self.max_turns)
            .field("replaces", &self.replaces)
            .finish()
    }
}

/// What one file in the agents dir is, as far as the directory loader is concerned.
#[derive(Debug)]
pub enum AgentDefDocument {
    Def(Box<SpecializedAgentDef>),
    /// A `harness:` document: read by the implementation's harness-profile loader, skipped here.
    HarnessProfile,
    Malformed(String),
}

/// Classify one agents-dir document. A profile is recognised before the def parse, so it is a
/// deliberate skip rather than a parse failure.
pub fn read_agent_def_document(yaml: &str) -> AgentDefDocument {
    match crate::api::harness_profile::names_a_harness(yaml) {
        Ok(true) => return AgentDefDocument::HarnessProfile,
        Ok(false) => {}
        Err(e) => return AgentDefDocument::Malformed(e),
    }
    match serde_yaml::from_str::<SpecializedAgentDef>(yaml) {
        Ok(def) => AgentDefDocument::Def(Box::new(def)),
        Err(e) => AgentDefDocument::Malformed(e.to_string()),
    }
}

/// Where a caller's specialized-agent defs come from: the `<tddyhome>/agents` directory read
/// and parsed. The registry (`tddy-model-registry`'s name guard) and the workflow backend
/// (`tddy-coder`) resolve against this port instead of this crate's implementation, so their
/// edge to it is the interface alone.
///
/// [`DirectoryAgentDefs`] is the canonical source — the same read every caller must agree on,
/// defined here so a caller (and its tests) can hold the real reading without depending on the
/// implementation. A different source is a caller's own to define.
pub trait AgentDefSource: Send + Sync {
    /// The resolved def set of `dir`: every `*.yaml` def in it, and nothing else. A malformed
    /// file is skipped with a warning naming it; a missing `dir` is the ordinary empty
    /// `<tddyhome>`, an empty set and not an error.
    fn resolve_defs_on(
        &self,
        fs: &dyn tddy_fs_contract::Fs,
        dir: &std::path::Path,
    ) -> Vec<SpecializedAgentDef> {
        directory_agent_defs(fs, dir)
    }
}

/// The canonical [`AgentDefSource`]: the `<tddyhome>/agents` directory read through the
/// filesystem port and parsed by [`read_agent_def_document`].
pub struct DirectoryAgentDefs;

impl AgentDefSource for DirectoryAgentDefs {}

/// Every `*.yaml` file in `dir` parsed into a [`SpecializedAgentDef`]. A malformed file (invalid
/// YAML, missing required fields, or an unrecognized `tools` entry) is skipped — logged, not a
/// panic and not a silent empty result for the whole directory. A missing `dir` yields an empty
/// list (not an error) — a fresh `<tddyhome>` with no user-defined agents is the common case.
fn directory_agent_defs(
    fs: &dyn tddy_fs_contract::Fs,
    dir: &std::path::Path,
) -> Vec<SpecializedAgentDef> {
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
