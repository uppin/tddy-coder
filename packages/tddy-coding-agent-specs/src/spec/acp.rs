use std::path::PathBuf;

use tddy_actions_contract::ToolHost;
use tddy_actions_tools::{render_argv, ResolvedTool, TemplateParams, ToolDef, ToolError};
use tddy_agent_backend_api::api::acp::AcpAgentCommand;
use tddy_coding_agent_specs_api::api::CodingAgentSpec;
use thiserror::Error;

/// Why an agent's ACP command cannot be rendered.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum AcpCommandError {
    #[error("agent {agent} declares no acp section, so it has no ACP command")]
    NoAcpSection { agent: String },
    #[error("agent {agent}'s acp command renders no program")]
    EmptyCommand { agent: String },
    #[error(transparent)]
    Render(#[from] ToolError),
}

/// Whether `def`'s binary was not named by its `binary.env` on `host`: it was found by the `PATH`
/// search for `binary.command`, as `bunx` is. A `coding_agent.acp.command` that runs a package
/// through a runner renders `package_runner` from this.
pub fn package_runner(def: &ToolDef, host: &dyn ToolHost) -> bool {
    match def.binary.env.as_deref() {
        Some(var) => host.env_var(var).is_none(),
        None => true,
    }
}

/// The command an ACP launch of `spec`'s agent runs: its `coding_agent.acp.command` rendered with
/// `tool` (the agent's resolved binary) as `{binary}`, `package_runner` and `route_args` bound,
/// and the section's own `env`. The first rendered entry is the program.
pub fn acp_command(
    spec: &CodingAgentSpec,
    tool: &ResolvedTool,
    package_runner: bool,
    route_args: Vec<String>,
) -> Result<AcpAgentCommand, AcpCommandError> {
    let acp = spec.acp().ok_or_else(|| AcpCommandError::NoAcpSection {
        agent: spec.id.clone(),
    })?;
    let params = TemplateParams::new()
        .with_flag("package_runner", package_runner)
        .with_list("route_args", route_args);
    let argv = render_argv(&acp.run_section(), tool, &params)?;
    let (program, args) = argv
        .split_first()
        .ok_or_else(|| AcpCommandError::EmptyCommand {
            agent: spec.id.clone(),
        })?;
    // `env` is the launch env (`acp.env`): the launcher computes the agent's whole
    // environment from it with `AgentEnvBase::agent_env` (`#agent-tools 28/28`).
    Ok(AcpAgentCommand {
        program: PathBuf::from(program),
        args: args.to_vec(),
        env: acp
            .env
            .iter()
            .map(|(name, value)| (name.clone(), value.clone()))
            .collect(),
        cwd: None,
    })
}
