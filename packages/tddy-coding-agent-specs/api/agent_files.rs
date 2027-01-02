//! The port a run reads its coding-agent tool files through: what they declare, and an agent's
//! launch rendered from them.

use std::collections::BTreeMap;
use std::path::{Path, PathBuf};
use std::sync::Arc;

use tddy_actions_contract::ToolHost;
use tddy_agent_backend_api::api::acp::AcpAgentCommand;
use tddy_agent_backend_api::api::adapters::{
    HeadlessModelListing, HeadlessProtocol, HeadlessRenderer,
};
use tddy_agent_backend_api::api::provider_route::RoutedAgent;
use tddy_fs_contract::Fs;

use super::{CodingAgentSpec, CodingAgents};

/// Why a host's agent files do not give what was asked. Carries the implementation's error and its
/// sources.
pub type AgentFilesError = Box<dyn std::error::Error + Send + Sync>;

/// The coding agents and the session types one set of tool files declares.
pub trait DeclaredAgents: CodingAgents {
    /// What the tool file of agent `id` says it is.
    fn summary_of(&self, id: &str) -> Option<&str>;
    /// The one session type declared with the `tddy_coder` launch. `None`: none is, or several are.
    fn tddy_coder_session_type(&self) -> Option<&str>;
}

/// A headless agent as this host resolved it.
pub struct HeadlessLaunch {
    pub spec: CodingAgentSpec,
    pub renderer: Arc<dyn HeadlessRenderer>,
    pub protocol: HeadlessProtocol,
    pub listing: Option<HeadlessModelListing>,
    pub routed: RoutedAgent,
}

/// An agent's ACP launch as this host resolved it.
pub struct AcpLaunch {
    pub command: AcpAgentCommand,
    /// The hooks adapter the spec names. Whether this build has it is the caller's to check.
    pub hooks_adapter: Option<String>,
    /// The agent's resolved deps, by tool id.
    pub deps: BTreeMap<String, PathBuf>,
    pub routed: RoutedAgent,
}

/// Loads coding-agent tool files, and renders an agent's launch from them.
pub trait AgentFiles: Send + Sync {
    /// The built-in agents, without a host's overrides.
    fn builtin(&self) -> &dyn DeclaredAgents;

    /// The built-in agents with `tools_dir` (`<tddyhome>/tools`) applied.
    fn load(
        &self,
        fs: &dyn Fs,
        tools_dir: &Path,
    ) -> Result<Box<dyn DeclaredAgents>, AgentFilesError>;

    /// The headless launch of agent `agent`, resolved with its deps against `host`.
    fn headless(
        &self,
        fs: &Arc<dyn Fs>,
        tools_dir: &Path,
        agent: &str,
        host: &dyn ToolHost,
    ) -> Result<HeadlessLaunch, AgentFilesError>;

    /// The ACP launch of agent `agent`, resolved with its deps against `host`.
    fn acp(
        &self,
        fs: &dyn Fs,
        tools_dir: &Path,
        agent: &str,
        host: &dyn ToolHost,
    ) -> Result<AcpLaunch, AgentFilesError>;
}
