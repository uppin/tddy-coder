//! ACP hooks adapters: the Rust code a declared ACP agent's driver runs with, by name
//! (`#agent-tools 11/12`).
//!
//! PRD: `docs/ft/coder/changelog/2026-11-04-acp-agents-from-specs.md`.
//!
//! A spec's `coding_agent.acp` section declares *how the agent is launched*. What the driver does
//! around a session — run `codex login` and retry once on an auth-like error — is runtime
//! behaviour that cannot be YAML, so
//! the section only **names** an adapter (`hooks_adapter: codex-acp-login`). Neither
//! [`super::AdapterRegistry`] (stream parsers) nor [`super::LaunchAdapters`] (PTY output readers)
//! has this shape: an ACP hooks adapter acts on the command before it is spawned and hands the
//! driver its [`AcpAgentHooks`], so it has a registry of its own ([`AcpHooksAdapters`]).

use std::collections::BTreeMap;
use std::fmt;
use std::path::PathBuf;
use std::sync::Arc;

use crate::backend::acp_driver::{AcpAgentCommand, AcpAgentHooks};
use crate::error::BackendError;
use crate::provider_route::HarnessRoute;

pub use super::codex_acp_login::{CodexAcpLogin, CODEX_ACP_LOGIN, CODEX_DEP};

pub use tddy_agent_backend_api::api::adapters::{
    AcpHooksAdapter, AcpHooksLaunch, AcpOpenScope, PreparedAcpHooks,
};

/// The ACP hooks adapters this build has, by name.
#[derive(Clone, Default)]
pub struct AcpHooksAdapters {
    adapters: BTreeMap<String, Arc<dyn AcpHooksAdapter>>,
}

impl fmt::Debug for AcpHooksAdapters {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_set().entries(self.adapters.keys()).finish()
    }
}

impl tddy_agent_backend_api::api::adapters::AcpHooksRegistry for AcpHooksAdapters {
    fn get(&self, name: &str) -> Option<Arc<dyn AcpHooksAdapter>> {
        AcpHooksAdapters::get(self, name)
    }
    fn contains(&self, name: &str) -> bool {
        AcpHooksAdapters::contains(self, name)
    }
    fn names(&self) -> Vec<String> {
        AcpHooksAdapters::names(self).map(str::to_string).collect()
    }
}

impl AcpHooksAdapters {
    /// Every ACP hooks adapter this build registers: [`CODEX_ACP_LOGIN`] ([`CodexAcpLogin`]).
    pub fn builtin() -> Self {
        let builtin: [Arc<dyn AcpHooksAdapter>; 1] = [Arc::new(CodexAcpLogin)];
        Self {
            adapters: builtin
                .into_iter()
                .map(|adapter| (adapter.name().to_string(), adapter))
                .collect(),
        }
    }

    /// The adapter registered as `name`.
    pub fn get(&self, name: &str) -> Option<Arc<dyn AcpHooksAdapter>> {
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

#[cfg(test)]
mod tests {
    use pretty_assertions::assert_eq;

    use super::*;

    #[test]
    fn the_builtin_acp_hooks_adapters_are_codex_acp_login() {
        // Given
        let adapters = AcpHooksAdapters::builtin();

        // When
        let names: Vec<&str> = adapters.names().collect();

        // Then
        assert_eq!(names, vec![CODEX_ACP_LOGIN]);
    }

    #[test]
    fn each_builtin_acp_hooks_adapter_answers_to_its_name_and_an_unregistered_name_is_absent() {
        // Given
        let adapters = AcpHooksAdapters::builtin();

        // When
        let found = (
            adapters
                .get(CODEX_ACP_LOGIN)
                .map(|adapter| adapter.name().to_string()),
            adapters.contains("claude-acp-login"),
        );

        // Then
        assert_eq!(found, (Some(CODEX_ACP_LOGIN.to_string()), false));
    }
}
