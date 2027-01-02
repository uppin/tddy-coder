//! [`AgentFiles`] over the embedded specs and the tool files of a host.

use std::path::Path;
use std::sync::Arc;

use tddy_actions_contract::ToolHost;
use tddy_actions_tools::{ResolvedTool, ToolError};
use tddy_agent_backend_api::api::adapters::{LaunchAdapterRegistry, StreamAdapterRegistry};
use tddy_coding_agent_specs_api::api::agent_files::{
    AcpLaunch, AgentFiles, AgentFilesError, DeclaredAgents, HeadlessLaunch,
};
use tddy_fs_contract::Fs;

use crate::headless::SpecHeadlessRenderer;
use crate::{
    acp_command, coding_agent_spec_of, load_agent_registry, package_runner, routed_agent,
    AgentEnvBase, CodingAgentRegistry,
};

/// [`AgentFiles`] over the embedded specs and the tool files of a host, with the adapter registries
/// its caller's build has.
pub struct SpecAgentFiles {
    stream_adapters: Arc<dyn StreamAdapterRegistry>,
    launch_adapters: Arc<dyn LaunchAdapterRegistry>,
}

impl SpecAgentFiles {
    pub fn new(
        stream_adapters: Arc<dyn StreamAdapterRegistry>,
        launch_adapters: Arc<dyn LaunchAdapterRegistry>,
    ) -> Self {
        Self {
            stream_adapters,
            launch_adapters,
        }
    }
}

#[derive(Debug, thiserror::Error)]
enum AgentFilesRefusal {
    #[error("the coding agent registry")]
    Registry(#[source] ToolError),
    #[error("no `{0}` tool is declared")]
    Undeclared(String),
    #[error("`{0}` resolved to no tool")]
    Unresolved(String),
}

impl AgentFiles for SpecAgentFiles {
    fn builtin(&self) -> &dyn DeclaredAgents {
        CodingAgentRegistry::builtin_cached()
    }

    fn load(
        &self,
        fs: &dyn Fs,
        tools_dir: &Path,
    ) -> Result<Box<dyn DeclaredAgents>, AgentFilesError> {
        Ok(Box::new(CodingAgentRegistry::load(fs, tools_dir)?))
    }

    fn headless(
        &self,
        fs: &Arc<dyn Fs>,
        tools_dir: &Path,
        agent: &str,
        host: &dyn ToolHost,
    ) -> Result<HeadlessLaunch, AgentFilesError> {
        let registry =
            load_agent_registry(&**fs, tools_dir).map_err(AgentFilesRefusal::Registry)?;
        let def = registry
            .get(agent)
            .ok_or_else(|| AgentFilesRefusal::Undeclared(agent.to_string()))?;
        let spec = coding_agent_spec_of(def)?;
        // The closure lists deps before their dependents, so the agent's own tool comes last.
        let mut closure = registry.resolve_closure(&[agent], host)?;
        let tool: ResolvedTool = closure
            .pop()
            .ok_or_else(|| AgentFilesRefusal::Unresolved(agent.to_string()))?;
        let renderer = SpecHeadlessRenderer::new(
            fs.clone(),
            spec.clone(),
            tool,
            &closure,
            self.stream_adapters.clone(),
            self.launch_adapters.clone(),
        )?
        .with_env_base(AgentEnvBase::load_on(&**fs, tools_dir)?);
        let protocol = renderer.protocol();
        let listing = renderer.model_listing()?;
        let routed = routed_agent(&spec);
        Ok(HeadlessLaunch {
            spec,
            renderer: Arc::new(renderer),
            protocol,
            listing,
            routed,
        })
    }

    fn acp(
        &self,
        fs: &dyn Fs,
        tools_dir: &Path,
        agent: &str,
        host: &dyn ToolHost,
    ) -> Result<AcpLaunch, AgentFilesError> {
        let registry = load_agent_registry(fs, tools_dir).map_err(AgentFilesRefusal::Registry)?;
        let def = registry
            .get(agent)
            .ok_or_else(|| AgentFilesRefusal::Undeclared(agent.to_string()))?;
        let spec = coding_agent_spec_of(def)?;
        // The closure lists deps before their dependents, so the agent's own tool comes last.
        let mut closure = registry.resolve_closure(&[agent], host)?;
        let tool = closure
            .pop()
            .ok_or_else(|| AgentFilesRefusal::Unresolved(agent.to_string()))?;
        let mut command = acp_command(&spec, &tool, package_runner(def, host), Vec::new())?;
        command.env = AgentEnvBase::load_on(fs, tools_dir)?.agent_env(
            &spec,
            std::env::vars_os(),
            &command.env,
        );
        let hooks_adapter = spec.acp().and_then(|acp| acp.hooks_adapter.clone());
        let deps = closure
            .into_iter()
            .map(|dep| (dep.id, dep.binary))
            .collect();
        let routed = routed_agent(&spec);
        Ok(AcpLaunch {
            command,
            hooks_adapter,
            deps,
            routed,
        })
    }
}
