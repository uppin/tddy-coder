//! Maps configured agent allowlist entries to display rows shared by ListAgents-style surfaces.
//!
//! Moved here from `tddy-discovery` (#flat-ports 6/16): the mapping is the daemon's own
//! ListAgents vocabulary — its config entries and its model registry's assistants — so the
//! kernel that owns both no longer reaches into the discovery implementation for it.

use tddy_service_interface::proto::models::AssistantEntry;

use tddy_daemon_kernel_config::DaemonConfig;

/// One row in a `ListAgents`-style answer: backend id and the label shown in pickers.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AgentAllowlistRow {
    pub id: String,
    pub display_label: String,
}

/// A configured backend from the daemon operator's allowlist, before registry assistants are appended.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ConfiguredAgentAllowlistEntry {
    pub id: String,
    pub label: Option<String>,
}

/// Builds allowlist rows from this daemon's config and optional registry assistants.
pub fn agent_allowlist_rows(
    config: &DaemonConfig,
    assistants: &[AssistantEntry],
) -> Vec<AgentAllowlistRow> {
    let configured: Vec<ConfiguredAgentAllowlistEntry> = config
        .allowed_agents()
        .iter()
        .map(|a| ConfiguredAgentAllowlistEntry {
            id: a.id.clone(),
            label: a.label.clone(),
        })
        .collect();
    agent_allowlist_rows_from_configured(&configured, assistants)
}

/// The agents this daemon can start a session as: one row per configured allowlist entry,
/// followed by one per assistant in the daemon's model registry.
///
/// Both sources feed `--agent <id>` — a config entry names a coding backend, an assistant names a
/// `SpecializedAgentDef` projected from the registry — so they belong in one list. Config comes
/// first because those are the daemon operator's own, deliberately-listed backends.
///
/// Labels use the same fallback rule throughout: a blank label falls back to the id.
pub fn agent_allowlist_rows_from_configured(
    configured: &[ConfiguredAgentAllowlistEntry],
    assistants: &[AssistantEntry],
) -> Vec<AgentAllowlistRow> {
    log::debug!(
        "agent_allowlist_rows: building {} allowed_agents row(s) and {} assistant row(s)",
        configured.len(),
        assistants.len()
    );
    let configured = configured.iter().map(|a| {
        let display_label = labelled(a.label.as_deref(), &a.id);
        log::info!(
            "agent_allowlist_rows: id={} display_label={}",
            a.id,
            display_label
        );
        AgentAllowlistRow {
            id: a.id.clone(),
            display_label,
        }
    });
    let registry = assistants.iter().map(|assistant| AgentAllowlistRow {
        id: assistant.name.clone(),
        display_label: labelled(Some(assistant.label.as_str()), &assistant.name),
    });
    configured.chain(registry).collect()
}

/// `label` when it carries something after trimming, else the `id` it belongs to.
fn labelled(label: Option<&str>, id: &str) -> String {
    label
        .map(str::trim)
        .filter(|s| !s.is_empty())
        .map(str::to_string)
        .unwrap_or_else(|| id.to_string())
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn agent_allowlist_rows_match_list_agents_label_rules() {
        let configured = vec![
            ConfiguredAgentAllowlistEntry {
                id: "zebra-backend".into(),
                label: Some("Zebra".into()),
            },
            ConfiguredAgentAllowlistEntry {
                id: "alpha-backend".into(),
                label: None,
            },
        ];
        let rows = agent_allowlist_rows_from_configured(&configured, &[]);
        assert_eq!(rows.len(), 2);
        assert_eq!(rows[0].id, "zebra-backend");
        assert_eq!(rows[0].display_label, "Zebra");
        assert_eq!(rows[1].id, "alpha-backend");
        assert_eq!(rows[1].display_label, "alpha-backend");
    }

    #[test]
    fn agent_allowlist_rows_blank_trimmed_label_falls_back_to_id() {
        let configured = vec![ConfiguredAgentAllowlistEntry {
            id: "only-id".into(),
            label: Some("   ".into()),
        }];
        let rows = agent_allowlist_rows_from_configured(&configured, &[]);
        assert_eq!(rows.len(), 1);
        assert_eq!(rows[0].display_label, "only-id");
    }
}
