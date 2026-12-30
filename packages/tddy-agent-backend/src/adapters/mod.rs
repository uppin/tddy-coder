//! Stream adapters: the Rust code a declared coding agent's output is read through, by name.
//!
//! Changeset: `docs/dev/changesets/2026-11-02-agent-tools-claude-headless.md` (`#agent-tools 6/12`).
//!
//! A coding agent's tool file (`tddy-coding-agent-specs`) declares *how it is launched*; how its
//! output is *read* is a runtime protocol that cannot be YAML. So a spec's `coding_agent.headless`
//! section only **names** an adapter (`adapter: claude-stream-json`), and the [`AdapterRegistry`]
//! maps that name to the parser that already reads the agent's stream. A spec naming a name the
//! registry does not hold is refused when it loads.
//!
//! The registry lives here, beside the parsers it wraps, and not in the specs crate: the specs crate
//! depends on this one, so it validates names against [`AdapterRegistry::builtin`] directly and no
//! dependency points back.
//!
//! [`launch`] holds the PTY-side adapters (`#agent-tools 8/12`): `opencode-models` reads a model
//! listing and `warp-resume-token` scrapes a resume token off an exited session's terminal. Their
//! shapes are not a stream's, so they have their own traits and registry ([`LaunchAdapters`]).
//!
//! [`acp_hooks`] holds the ACP side (`#agent-tools 11/12`): `codex-acp-login`, named by a spec's
//! `coding_agent.acp.hooks_adapter` and held in its own registry ([`AcpHooksAdapters`]).
//!
//! [`headless`] is the other half of the seam: the port a spec-driven renderer implements, so the
//! consumers in this crate (`ClaudeCodeBackend`, `HeadlessDriver`) can launch from a spec without
//! naming the specs crate.

pub mod acp_hooks;
mod antigravity_models;
mod claude_stream_json;
mod codex_acp_login;
mod codex_jsonl;
pub mod conversation_id;
mod cursor_models;
mod cursor_stream;
pub mod headless;
pub mod launch;
mod opencode_models;
mod oz_ndjson;
mod warp_resume_token;

use std::collections::BTreeMap;
use std::fmt;
use std::sync::Arc;

/// The error a [`HeadlessRenderer`] and a [`StreamAdapter`] report, named here for implementors
/// outside this crate.
pub use crate::error::BackendError as AdapterError;
// `#agent-tools 11/12`: what an ACP agent's driver runs with around a session — the Codex login
// retry. Neither a stream nor a PTY reader, so a registry of its own.
pub use acp_hooks::{
    AcpHooksAdapter, AcpHooksAdapters, AcpHooksLaunch, AcpOpenScope, CodexAcpLogin,
    PreparedAcpHooks, CODEX_ACP_LOGIN, CODEX_DEP,
};
pub use antigravity_models::{AntigravityModels, ANTIGRAVITY_MODELS};
pub use claude_stream_json::ClaudeStreamJson;
// `#agent-tools 9/12`: the stream adapters of Cursor's, Codex's and Oz's headless runs, and Cursor's
// model listing.
pub use codex_jsonl::{CodexJsonl, CODEX_JSONL};
pub use cursor_models::{CursorModels, CURSOR_MODELS};
pub use cursor_stream::{CursorStream, CURSOR_STREAM};
pub use headless::{HeadlessInvocation, HeadlessMcpServer, HeadlessRenderer, HeadlessTurn};
// `#agent-tools 15/19`: what a workflow turn runs with beyond its argv, declared as the spec's
// `coding_agent.headless` protocol fields.
pub use headless::{
    render_env, EnvTemplate, FreshSession, GoalParams, HeadlessModelListing, HeadlessProtocol,
    RouteModel, ScratchDir, SystemPromptDelivery,
};
pub use oz_ndjson::{OzNdjson, OZ_NDJSON};
// `#agent-tools 8/12`: what a PTY launch reads its agent's own output through — a model listing,
// a resume token. Not stream adapters, so a registry of their own ([`launch::LaunchAdapters`]).
pub use launch::{LaunchAdapters, ModelsAdapter, ResumeTokenAdapter};
// `#agent-tools 14/19`: what mints a session's conversation id before its first start (Cursor's
// `agent create-chat`), named by a spec's `coding_agent.conversation`.
pub use conversation_id::{
    AgentOnTarget, ConversationIdAdapter, ConversationMint, ConversationMintError,
    CursorCreateChat, TargetAgentRun, CURSOR_CREATE_CHAT,
};
pub use opencode_models::{OpenCodeModels, OPENCODE_MODELS};
pub use warp_resume_token::{WarpResumeToken, WARP_RESUME_TOKEN};

/// The adapter that reads Claude Code's `--output-format stream-json --verbose`.
pub const CLAUDE_STREAM_JSON: &str = "claude-stream-json";

pub use tddy_agent_backend_api::api::adapters::{
    StreamAdapter, StreamResult, StreamSinks, TurnEnding, TurnFinished, TurnTranscript,
};

/// The stream adapters this build has, by name.
#[derive(Clone, Default)]
pub struct AdapterRegistry {
    adapters: BTreeMap<String, Arc<dyn StreamAdapter>>,
}

impl fmt::Debug for AdapterRegistry {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.adapters.keys()).finish()
    }
}

impl AdapterRegistry {
    /// Every adapter this build registers: [`CLAUDE_STREAM_JSON`] ([`ClaudeStreamJson`]).
    /// `#agent-tools 9/12` adds Cursor's, Codex's and Oz's.
    pub fn builtin() -> Self {
        let all: [Arc<dyn StreamAdapter>; 4] = [
            Arc::new(ClaudeStreamJson),
            Arc::new(CursorStream),
            Arc::new(CodexJsonl),
            Arc::new(OzNdjson),
        ];
        let adapters = all
            .into_iter()
            .map(|adapter| (adapter.name().to_string(), adapter))
            .collect();
        Self { adapters }
    }

    /// The adapter registered as `name`.
    pub fn get(&self, name: &str) -> Option<Arc<dyn StreamAdapter>> {
        self.adapters.get(name).cloned()
    }

    /// Whether an adapter is registered as `name`.
    pub fn contains(&self, name: &str) -> bool {
        self.adapters.contains_key(name)
    }

    /// The registered names, in order.
    pub fn names(&self) -> impl Iterator<Item = &str> {
        self.adapters.keys().map(String::as_str)
    }
}

impl tddy_agent_backend_api::api::adapters::StreamAdapterRegistry for AdapterRegistry {
    fn get(&self, name: &str) -> Option<Arc<dyn StreamAdapter>> {
        AdapterRegistry::get(self, name)
    }
    fn contains(&self, name: &str) -> bool {
        AdapterRegistry::contains(self, name)
    }
    fn names(&self) -> Vec<String> {
        AdapterRegistry::names(self).map(str::to_string).collect()
    }
}

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn the_builtin_registry_lists_claude_stream_json() {
        // Given
        let registry = AdapterRegistry::builtin();

        // When
        let names: Vec<&str> = registry.names().collect();

        // Then
        assert_eq!(
            names,
            vec![CLAUDE_STREAM_JSON, CODEX_JSONL, CURSOR_STREAM, OZ_NDJSON]
        );
    }

    #[test]
    fn the_builtin_claude_stream_json_adapter_answers_to_its_name() {
        // Given
        let registry = AdapterRegistry::builtin();

        // When
        let adapter = registry.get(CLAUDE_STREAM_JSON);

        // Then
        assert_eq!(
            adapter.map(|adapter| adapter.name().to_string()),
            Some(CLAUDE_STREAM_JSON.to_string())
        );
    }

    #[test]
    fn a_name_no_adapter_is_registered_as_is_absent_while_claude_stream_json_is_present() {
        // Given
        let registry = AdapterRegistry::builtin();

        // When
        let present = (
            registry.contains(CLAUDE_STREAM_JSON),
            registry.contains("claude-ndjson-v2"),
        );

        // Then
        assert_eq!(present, (true, false));
    }

    /// Specs are validated against the interface's name lists, while launches look adapters up in
    /// these registries: a name in one and not the other would pass or fail at the wrong time.
    #[test]
    fn the_builtin_registries_hold_exactly_the_names_the_interface_lists() {
        use tddy_agent_backend_api::api::adapters as interface;

        // Given
        let streams = AdapterRegistry::builtin();
        let launches = LaunchAdapters::builtin();
        let hooks = AcpHooksAdapters::builtin();

        // When
        let registered: [Vec<&str>; 5] = [
            streams.names().collect(),
            launches.models_names().collect(),
            launches.resume_token_names().collect(),
            launches.conversation_id_names().collect(),
            hooks.names().collect(),
        ];

        // Then
        assert_eq!(
            registered,
            [
                interface::STREAM_ADAPTER_NAMES.to_vec(),
                interface::MODELS_ADAPTER_NAMES.to_vec(),
                interface::RESUME_TOKEN_ADAPTER_NAMES.to_vec(),
                interface::CONVERSATION_ID_ADAPTER_NAMES.to_vec(),
                interface::ACP_HOOKS_ADAPTER_NAMES.to_vec(),
            ]
        );
    }
}
