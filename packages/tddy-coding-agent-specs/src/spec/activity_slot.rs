use tddy_coding_agent_specs_api::api::{ActivitySlot, EntryKind, TRANSCRIPT_PATH_VARIABLES};

/// Why `slot` cannot be read: a source naming a transcript it does not declare, a path naming an
/// unknown variable, a hook message naming no field, or an entry missing the value its kind needs.
pub(crate) fn validate_activity_slot(slot: &ActivitySlot) -> Result<(), String> {
    for (kind, source) in [("messages", slot.messages), ("tool_calls", slot.tool_calls)] {
        if source.reads_transcript() && slot.transcript.is_none() {
            return Err(format!(
                "{kind} are read from a transcript, and the slot declares no `transcript`"
            ));
        }
    }
    for source in &slot.hook_messages {
        if source.event.trim().is_empty() || source.field.trim().is_empty() {
            return Err("a hook message names no event or no field".to_string());
        }
    }
    let Some(transcript) = &slot.transcript else {
        return Ok(());
    };
    for variable in transcript.path.variables() {
        if !TRANSCRIPT_PATH_VARIABLES.contains(&variable) {
            return Err(format!(
                "transcript.path '{}' names unknown variable '{{{variable}}}'",
                transcript.path.as_str()
            ));
        }
    }
    for rule in transcript.lines.iter().flat_map(|line| &line.emit) {
        let missing = match rule.kind {
            EntryKind::UserMessage | EntryKind::AgentMessage if rule.text.is_none() => Some("text"),
            EntryKind::ToolUse if rule.name.is_none() => Some("name"),
            _ => None,
        };
        if let Some(missing) = missing {
            let kind = serde_json::to_value(rule.kind)
                .ok()
                .and_then(|kind| kind.as_str().map(str::to_string))
                .unwrap_or_default();
            return Err(format!(
                "transcript: an entry of kind {kind} names no {missing}"
            ));
        }
    }
    Ok(())
}
