use tddy_coding_agent_specs_api::api::CodingAgentSpec;
use thiserror::Error;

use crate::slots::tools::render_flag_per_value;

/// The variant a split session's agent runs as: on this host, against a codebase on another daemon
/// or in a jail, so nothing from the checkout may configure it and none of its native filesystem or
/// shell tools may run (`#agent-tools 10/12`).
pub const HOST_AGENT_VARIANT: &str = "host_agent";

/// Why a variant cannot be rendered.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum VariantError {
    #[error("agent {agent} declares no variant {variant:?}; it declares {declared:?}")]
    Unknown {
        agent: String,
        variant: String,
        declared: Vec<String>,
    },
    #[error(
        "agent {agent}: variant {variant:?} withdraws native tools, but its tool_deny slot is unsupported"
    )]
    DenyUnsupported { agent: String, variant: String },
}

/// The flags variant `name` of `spec` adds to a launch: its `args`, then `tool_deny`'s flag once per
/// `withdraw_native` tool. Refused for a variant the agent does not declare, naming the ones it
/// does, and for one that withdraws tools through an `unsupported` deny slot.
pub fn variant_args(spec: &CodingAgentSpec, name: &str) -> Result<Vec<String>, VariantError> {
    let variant = spec
        .agent
        .variants
        .get(name)
        .ok_or_else(|| VariantError::Unknown {
            agent: spec.id.clone(),
            variant: name.to_string(),
            declared: spec.agent.variants.keys().cloned().collect(),
        })?;
    let mut args = variant.args.clone();
    if !variant.withdraw_native.is_empty() {
        let deny = spec
            .agent
            .tool_deny
            .flag()
            .ok_or_else(|| VariantError::DenyUnsupported {
                agent: spec.id.clone(),
                variant: name.to_string(),
            })?;
        args.extend(render_flag_per_value(deny, &variant.withdraw_native));
    }
    Ok(args)
}

/// The flags variant `name` of `spec` loads the hooks file at `hooks_file` with: its `hooks_flag`
/// and the path, or nothing when it declares none. Refused, as [`variant_args`] is, for a variant
/// the agent does not declare.
pub fn variant_hooks_args(
    spec: &CodingAgentSpec,
    name: &str,
    hooks_file: &std::path::Path,
) -> Result<Vec<String>, VariantError> {
    let variant = spec
        .agent
        .variants
        .get(name)
        .ok_or_else(|| VariantError::Unknown {
            agent: spec.id.clone(),
            variant: name.to_string(),
            declared: spec.agent.variants.keys().cloned().collect(),
        })?;
    Ok(match &variant.hooks_flag {
        Some(flag) => vec![flag.clone(), hooks_file.to_string_lossy().into_owned()],
        None => Vec::new(),
    })
}
