use tddy_coding_agent_specs_api::api::ModelReportSource;

/// Why `sources` cannot be read: a field-less hook source, or a usage source on an agent that
/// declares no `usage` binding.
pub(crate) fn validate_model_report(
    sources: &[ModelReportSource],
    has_usage: bool,
) -> Result<(), String> {
    for source in sources {
        match source {
            ModelReportSource::HookField { field, .. } if field.trim().is_empty() => {
                return Err("a hook_field source names no field".to_string());
            }
            ModelReportSource::Usage { .. } if !has_usage => {
                return Err(
                    "a usage source reads the agent's usage binding, which it does not declare \
                     (coding_agent.usage)"
                        .to_string(),
                );
            }
            _ => {}
        }
    }
    Ok(())
}
