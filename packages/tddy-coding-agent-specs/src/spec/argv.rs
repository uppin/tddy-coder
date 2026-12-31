use tddy_actions_tools::{render_argv, ResolvedTool, RunSection, TemplateParams, Transport};
use tddy_coding_agent_specs_api::api::CodingAgentSpec;

use crate::spec::SpecError;

/// A resolved-tool view of `binary` for rendering `spec`'s argv templates with it, without
/// resolving anything on a host.
fn resolved_tool(spec: &CodingAgentSpec, binary: &std::path::Path) -> ResolvedTool {
    ResolvedTool {
        id: spec.id.clone(),
        command: binary
            .file_name()
            .map(|name| name.to_string_lossy().into_owned())
            .unwrap_or_default(),
        binary: binary.to_path_buf(),
        reads: Vec::new(),
        network: tddy_actions_tools::NetworkSection::default(),
    }
}

/// `spec`'s `run.argv` rendered with `binary`: the argv a PTY launch of this agent spawns, for a
/// caller that resolved the binary itself. `values` binds scalar template parameters, `flags` the
/// ones that are simply on, and `slots` splices as an empty list (a caller with slot arguments
/// renders through its launch slots instead).
pub fn render_run_argv(
    spec: &CodingAgentSpec,
    binary: &std::path::Path,
    values: &[(&str, &str)],
    flags: &[&str],
) -> Result<Vec<String>, SpecError> {
    let mut params = TemplateParams::new().with_list("slots", Vec::new());
    for (name, value) in values {
        if !value.is_empty() {
            params = params.with(name, value);
        }
    }
    for flag in flags {
        params = params.with_flag(flag, true);
    }
    render_argv(&spec.run, &resolved_tool(spec, binary), &params).map_err(|e| SpecError::Invalid {
        tool: spec.id.clone(),
        message: e.to_string(),
    })
}

/// The agent's model-listing command (`coding_agent.models.list_command`) rendered with `binary`,
/// and the adapter that reads its stdout. `None` for an agent whose catalogue is only `curated`.
/// The binary is bound as `{binary}` without resolving it on a host, so a caller that already
/// resolved it (a daemon probe) renders the listing for that binary.
pub fn model_listing_argv(
    spec: &CodingAgentSpec,
    binary: &std::path::Path,
) -> Option<Result<(Vec<String>, String), SpecError>> {
    let (list_command, adapter) = (
        spec.agent.models.list_command.as_ref()?,
        spec.agent.models.adapter.clone()?,
    );
    let tool = resolved_tool(spec, binary);
    let section = RunSection {
        transport: Transport::Stdio,
        argv: list_command.clone(),
        env: std::collections::BTreeMap::new(),
    };
    Some(
        render_argv(&section, &tool, &TemplateParams::new())
            .map(|argv| (argv, adapter))
            .map_err(|e| SpecError::Invalid {
                tool: spec.id.clone(),
                message: e.to_string(),
            }),
    )
}
