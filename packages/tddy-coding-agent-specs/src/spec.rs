//! The `coding_agent` extension: its schema's owner and checks, and how an agent's tool is read
//! into its spec.

pub(crate) mod acp;
pub(crate) mod activity_slot;
pub(crate) mod argv;
pub(crate) mod effort_slot;
pub(crate) mod model_report_slot;
pub(crate) mod pass_env;
pub(crate) mod route_slot;
pub(crate) mod turn_input_slot;
pub(crate) mod variant;

use tddy_actions_tools::{ExtensionOwner, ToolDef};
use tddy_agent_backend_api::api::adapters::{
    ACP_HOOKS_ADAPTER_NAMES, CONVERSATION_ID_ADAPTER_NAMES, MODELS_ADAPTER_NAMES,
    RESUME_TOKEN_ADAPTER_NAMES, STREAM_ADAPTER_NAMES,
};
use tddy_coding_agent_specs_api::api::{
    conversation::ConversationSlot, CodingAgentSection, CodingAgentSpec,
};
use thiserror::Error;

use crate::slots::hooks;
use crate::spec::activity_slot::validate_activity_slot;
use crate::spec::effort_slot::validate_effort_slot;
use crate::spec::model_report_slot::validate_model_report;
use crate::spec::pass_env::validate_env_entries;
use crate::spec::route_slot::route_slot_errors;
use crate::spec::turn_input_slot::validate_turn_input_slot;

/// The `extensions:` key this crate owns.
pub const CODING_AGENT_EXTENSION: &str = "coding_agent";

/// The [`ExtensionOwner`] of [`CODING_AGENT_EXTENSION`]: a section that does not deserialize as a
/// [`CodingAgentSection`] (an unknown field or slot kind) or that names an unknown hooks adapter is
/// refused, so a bad agent file never loads.
#[derive(Debug, Clone, Copy, Default)]
pub struct CodingAgentExtension;

impl ExtensionOwner for CodingAgentExtension {
    fn name(&self) -> &str {
        CODING_AGENT_EXTENSION
    }

    fn validate(&self, tool_id: &str, section: &serde_yaml::Value) -> Result<(), String> {
        // A spec whose `run.transport` is `acp` but which declares no `acp` section is refused where
        // an ACP launch reads the section: this seam sees the `coding_agent` section alone.
        // TODO(acp-agents): `ExtensionOwner::validate` would need the run section to refuse it here.
        let agent = parse_section(tool_id, section).map_err(|error| match error {
            SpecError::Invalid { message, .. } => message,
            other => other.to_string(),
        })?;
        if let Some(name) = agent
            .acp
            .as_ref()
            .and_then(|acp| acp.hooks_adapter.as_ref())
        {
            if !ACP_HOOKS_ADAPTER_NAMES.contains(&name.as_str()) {
                return Err(format!(
                    "acp.hooks_adapter {name} is not an ACP hooks adapter this build has"
                ));
            }
        }
        if let Some(name) = &agent.models.adapter {
            if !MODELS_ADAPTER_NAMES.contains(&name.as_str()) {
                return Err(format!(
                    "models.adapter {name} is not a launch adapter this build has"
                ));
            }
        }
        if agent.models.list_command.is_some() != agent.models.adapter.is_some() {
            return Err(
                "models.list_command and models.adapter are declared together or not at all"
                    .to_string(),
            );
        }
        if let Some(resume) = &agent.resume {
            if !RESUME_TOKEN_ADAPTER_NAMES.contains(&resume.adapter.as_str()) {
                return Err(format!(
                    "resume.adapter {} is not a launch adapter this build has",
                    resume.adapter
                ));
            }
        }
        match &agent.conversation {
            Some(ConversationSlot::Minted { adapter, .. })
                if !CONVERSATION_ID_ADAPTER_NAMES.contains(&adapter.as_str()) =>
            {
                return Err(format!(
                    "conversation.adapter {adapter} is not a launch adapter this build has"
                ));
            }
            Some(ConversationSlot::ResumeToken) if agent.resume.is_none() => {
                return Err(
                    "conversation kind resume_token needs a resume.adapter to read its token with"
                        .to_string(),
                );
            }
            _ => {}
        }
        if agent.placements.is_empty() {
            return Err(
                "placements is empty: an agent runs on at least one of host, jail".to_string(),
            );
        }
        if let Some(headless) = &agent.headless {
            if !STREAM_ADAPTER_NAMES.contains(&headless.adapter.as_str()) {
                return Err(crate::headless::HeadlessSpecError::UnknownAdapter {
                    agent: tool_id.to_string(),
                    adapter: headless.adapter.clone(),
                    registered: STREAM_ADAPTER_NAMES.join(", "),
                }
                .to_string());
            }
        }
        Ok(())
    }
}

/// The coding-agent view of `def`: refused when it has no `run:` section or no
/// `coding_agent` extension, or when that extension does not validate.
pub fn coding_agent_spec_of(def: &ToolDef) -> Result<CodingAgentSpec, SpecError> {
    let run = def.run.clone().ok_or_else(|| SpecError::NoRunSection {
        tool: def.id.clone(),
    })?;
    let section =
        def.extensions
            .get(CODING_AGENT_EXTENSION)
            .ok_or_else(|| SpecError::NotACodingAgent {
                tool: def.id.clone(),
            })?;
    Ok(CodingAgentSpec {
        id: def.id.clone(),
        run,
        agent: parse_section(&def.id, section)?,
    })
}

/// `section` as a [`CodingAgentSection`] whose hooks adapter this build has.
fn parse_section(
    tool_id: &str,
    section: &serde_yaml::Value,
) -> Result<CodingAgentSection, SpecError> {
    let invalid = |message: String| SpecError::Invalid {
        tool: tool_id.to_string(),
        message,
    };
    let agent: CodingAgentSection =
        serde_yaml::from_value(section.clone()).map_err(|e| invalid(e.to_string()))?;
    let hooks_adapter = hooks::adapter(&agent.hooks.adapter).map_err(|e| invalid(e.to_string()))?;
    validate_conversation_slot(
        agent.conversation.as_ref(),
        hooks_adapter,
        &agent.hooks.adapter,
    )
    .map_err(invalid)?;
    validate_env_entries(&agent.pass_env)
        .map_err(|e| format!("pass_env: {e}"))
        .map_err(invalid)?;
    if let Some(route) = &agent.route {
        route_slot_errors(route)
            .map_err(|e| format!("route: {e}"))
            .map_err(invalid)?;
    }
    if let Some(usage) = &agent.usage {
        usage
            .validate()
            .map_err(|e| format!("usage: {e}"))
            .map_err(invalid)?;
    }
    if let Some(effort) = &agent.effort {
        validate_effort_slot(effort)
            .map_err(|e| format!("effort: {e}"))
            .map_err(invalid)?;
    }
    if let Some(turn_input) = &agent.turn_input {
        validate_turn_input_slot(turn_input)
            .map_err(|e| format!("turn_input: {e}"))
            .map_err(invalid)?;
    }
    validate_model_report(&agent.model_report, agent.usage.is_some())
        .map_err(|e| format!("model_report: {e}"))
        .map_err(invalid)?;
    validate_home_dirs(&agent.home_dirs)
        .map_err(|e| format!("home_dirs: {e}"))
        .map_err(invalid)?;
    validate_activity_slot(&agent.activity)
        .map_err(|e| format!("activity: {e}"))
        .map_err(invalid)?;
    Ok(agent)
}

/// Validate `conversation.rotation` and `conversation.hook_reported` against `hooks_adapter`.
fn validate_conversation_slot(
    conversation: Option<&ConversationSlot>,
    hooks_adapter: &dyn hooks::HooksAdapter,
    adapter_name: &str,
) -> Result<(), String> {
    let installed = hooks_adapter.installed_events();
    if let Some(rotation) = conversation.and_then(|c| c.rotation()) {
        if let Some(missing) = rotation
            .hooks()
            .into_iter()
            .find(|h| !installed.contains(h))
        {
            return Err(format!(
                "conversation.rotation: hook {missing} is not installed by the {adapter_name} hooks adapter"
            ));
        }
    }
    if let Some((hook, id_field)) = conversation.and_then(|c| c.hook_reported()) {
        if !installed.contains(&hook) {
            return Err(format!(
                "conversation.hook: hook {hook} is not installed by the {adapter_name} hooks adapter"
            ));
        }
        if id_field.trim().is_empty() {
            return Err("conversation.id_field must not be empty".to_string());
        }
    }
    Ok(())
}

/// Each `home_dirs` entry must be a non-empty path relative to the agent's home that stays under
/// it: an absolute or `..`-climbing entry would put a directory outside the home into an
/// orchestrator's read reach.
fn validate_home_dirs(home_dirs: &[String]) -> Result<(), String> {
    for dir in home_dirs {
        let path = std::path::Path::new(dir);
        if dir.is_empty() {
            return Err("an entry is empty".to_string());
        }
        if path.is_absolute() {
            return Err(format!(
                "{dir} is absolute; it must be relative to the home"
            ));
        }
        if path
            .components()
            .any(|c| matches!(c, std::path::Component::ParentDir))
        {
            return Err(format!("{dir} climbs out of the home with `..`"));
        }
    }
    Ok(())
}

/// Why a tool is not a usable coding agent.
#[derive(Debug, Clone, PartialEq, Eq, Error)]
pub enum SpecError {
    #[error("tool {tool} has no coding_agent extension")]
    NotACodingAgent { tool: String },
    #[error("tool {tool} has no run section")]
    NoRunSection { tool: String },
    #[error("tool {tool}: coding_agent: {message}")]
    Invalid { tool: String, message: String },
}

#[cfg(test)]
mod placement_tests {
    use pretty_assertions::assert_eq;
    use tddy_actions_tools::RunSection;
    use tddy_coding_agent_specs_api::api::{
        CodingAgentSection, CodingAgentSpec, Placement, PlacementError,
    };

    /// The coding-agent view of a built-in spec file, read straight from its YAML: its `run` and
    /// `extensions.coding_agent` sections deserialized as they are declared.
    fn the_builtin_spec(id: &str, yaml: &str) -> CodingAgentSpec {
        let document: serde_yaml::Value = serde_yaml::from_str(yaml).unwrap();
        let run: RunSection = serde_yaml::from_value(document["run"].clone()).unwrap();
        let agent: CodingAgentSection =
            serde_yaml::from_value(document["extensions"]["coding_agent"].clone()).unwrap();
        CodingAgentSpec {
            id: id.to_string(),
            run,
            agent,
        }
    }

    fn warp() -> CodingAgentSpec {
        the_builtin_spec("warp", crate::WARP_SPEC_YAML)
    }

    #[test]
    fn a_host_only_spec_refuses_the_jail_naming_its_placements() {
        // When
        let refused = warp().require_placement(Placement::Jail);

        // Then
        assert_eq!(
            (
                refused.clone(),
                refused.map_err(|error| error.to_string()).unwrap_err()
            ),
            (
                Err(PlacementError::NotPlaced {
                    tool: "warp".to_string(),
                    placement: Placement::Jail,
                    placements: vec![Placement::Host],
                }),
                "warp cannot run in the jail: its spec's placements are [host]".to_string(),
            )
        );
    }

    #[test]
    fn a_host_only_spec_admits_the_host() {
        // When
        let admitted = warp().require_placement(Placement::Host);

        // Then
        assert_eq!(admitted, Ok(()));
    }

    #[test]
    fn a_spec_that_declares_no_placements_runs_on_the_host_and_in_a_jail() {
        // Given — claude.yaml declares no `placements`
        let claude = the_builtin_spec("claude", crate::CLAUDE_SPEC_YAML);

        // When
        let admitted = (
            claude.agent.placements.clone(),
            claude.require_placement(Placement::Host),
            claude.require_placement(Placement::Jail),
        );

        // Then
        assert_eq!(
            admitted,
            (vec![Placement::Host, Placement::Jail], Ok(()), Ok(()))
        );
    }
}

#[cfg(test)]
mod extension_validation_tests {
    use pretty_assertions::assert_eq;
    use tddy_actions_tools::ExtensionOwner;

    use super::CodingAgentExtension;

    /// The `coding_agent` section of the built-in OpenCode spec, as YAML.
    fn the_opencode_section() -> serde_yaml::Value {
        let document: serde_yaml::Value = serde_yaml::from_str(crate::OPENCODE_SPEC_YAML).unwrap();
        document["extensions"]["coding_agent"].clone()
    }

    fn validate(section: &serde_yaml::Value) -> Result<(), String> {
        CodingAgentExtension.validate("opencode", section)
    }

    #[test]
    fn the_builtin_opencode_section_validates() {
        // When
        let outcome = validate(&the_opencode_section());

        // Then
        assert_eq!(outcome, Ok(()));
    }

    #[test]
    fn a_models_adapter_the_build_does_not_hold_is_refused_naming_it() {
        // Given
        let mut section = the_opencode_section();
        section["models"]["adapter"] = serde_yaml::Value::String("no-such-adapter".to_string());

        // When
        let refused = validate(&section);

        // Then
        assert_eq!(
            refused,
            Err(
                "models.adapter no-such-adapter is not a launch adapter this build has".to_string()
            )
        );
    }

    #[test]
    fn a_models_list_command_without_its_adapter_is_refused() {
        // Given
        let mut section = the_opencode_section();
        section["models"]
            .as_mapping_mut()
            .unwrap()
            .remove("adapter");

        // When
        let refused = validate(&section);

        // Then
        assert_eq!(
            refused,
            Err(
                "models.list_command and models.adapter are declared together or not at all"
                    .to_string()
            )
        );
    }

    #[test]
    fn a_resume_adapter_the_build_does_not_hold_is_refused_naming_it() {
        // Given
        let mut section = the_opencode_section();
        section["resume"] = serde_yaml::from_str("adapter: no-such-adapter").unwrap();

        // When
        let refused = validate(&section);

        // Then
        assert_eq!(
            refused,
            Err(
                "resume.adapter no-such-adapter is not a launch adapter this build has".to_string()
            )
        );
    }

    #[test]
    fn an_empty_placements_list_is_refused() {
        // Given
        let mut section = the_opencode_section();
        section["placements"] = serde_yaml::Value::Sequence(Vec::new());

        // When
        let refused = validate(&section);

        // Then
        assert_eq!(
            refused,
            Err("placements is empty: an agent runs on at least one of host, jail".to_string())
        );
    }
}
