//! The agent rows `CatalogService.ListAgents` answers with: the config allowlist, the model
//! registry's assistants, and the harness profiles under `<data>/agents`.

use std::path::Path;

use tddy_agent_launch::spec_launch::HostCodingAgents;
use tddy_coding_agent_specs_api::api::CodingAgents;
use tddy_daemon_kernel_api::api::agent_list_mapping::agent_allowlist_rows;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_discovery_api::api::harness_profile::{harness_profile_rows, DirectoryHarnessProfiles};
use tddy_model_registry_api::api::assistants::RegistryAssistants;
use tddy_rpc::Status;
use tddy_service_interface::proto::catalog::AgentInfo as CatalogAgentInfo;
use tddy_service_interface::proto::catalog::SessionTypeInfo;
use tddy_service_interface::proto::types::AgentKind;

/// Every agent this daemon lists, in `ListAgents` order.
///
/// A registry this daemon has but cannot read is an error, not "there are no assistants" — a session
/// started against a missing agent id fails much later and much less clearly.
pub(super) async fn listed_agents(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    config: &DaemonConfig,
    tddy_data_dir: &Path,
    model_registry: Option<&dyn RegistryAssistants>,
    coding_agents: &HostCodingAgents,
) -> Result<(Vec<CatalogAgentInfo>, Vec<SessionTypeInfo>), Status> {
    let assistants = match model_registry {
        Some(registry) => registry.assistants().await?,
        None => Vec::new(),
    };
    let registry = coding_agents
        .listed_from(&**fs, &tddy_data_dir.join("tools"))
        .map_err(|e| Status::internal(format!("load the coding agent tools: {e}")))?;
    let profiles = DirectoryHarnessProfiles.profiles_in(&**fs, &tddy_data_dir.join("agents"));
    let agents = agent_allowlist_rows(config, &assistants)
        .into_iter()
        .map(|row| (row.id, row.display_label))
        .chain(harness_profile_rows(&profiles))
        .map(|(id, label)| agent_info(&*registry, id, label))
        .collect();
    Ok((agents, session_type_infos(&*registry)))
}

/// Every session type `registry` declares, as `ListAgents` serves them.
fn session_type_infos(registry: &dyn CodingAgents) -> Vec<SessionTypeInfo> {
    registry
        .session_types()
        .into_iter()
        .map(|declared| SessionTypeInfo {
            session_type: declared.session_type.clone(),
            label: declared.label.clone(),
            launch: declared.launch.name().to_string(),
        })
        .collect()
}

/// The row of agent `id`: a coding agent the registry holds, with its spec's id and the provider
/// kinds a route can point it at, or a model row with neither.
fn agent_info(registry: &dyn CodingAgents, id: String, label: String) -> CatalogAgentInfo {
    match registry.get(&id) {
        Some(spec) => CatalogAgentInfo {
            harness: spec.id.clone(),
            kind: AgentKind::CodingAgent as i32,
            route_providers: spec
                .route_support()
                .providers
                .iter()
                .map(ToString::to_string)
                .collect(),
            // The agent's metadata, from its spec, for a client that names no agent: the
            // session type that starts it, what it can do, what its launch argv binds, the
            // permission modes it takes, and its default model.
            session_type: registry
                .session_type_of(&spec.id)
                .filter(|session_type| registry.for_session_type(session_type).is_some())
                .map(str::to_string)
                .unwrap_or_default(),
            capabilities: spec
                .agent
                .capabilities
                .iter()
                .map(|capability| capability.name().to_string())
                .collect(),
            run_params: spec.argv_params().into_iter().collect(),
            permission_modes: spec.agent.permission_modes.clone(),
            default_model: spec.agent.models.default.clone(),
            placements: spec
                .agent
                .placements
                .iter()
                .map(|placement| placement.to_string())
                .collect(),
            effort_levels: spec
                .effort()
                .map(|slot| slot.levels.clone())
                .unwrap_or_default(),
            default_effort: spec
                .effort()
                .and_then(|slot| slot.default.clone())
                .unwrap_or_default(),
            id,
            label,
        },
        None => CatalogAgentInfo {
            id,
            label,
            kind: AgentKind::Model as i32,
            ..Default::default()
        },
    }
}

#[cfg(test)]
mod session_type_tests {
    use super::*;

    #[test]
    fn listagents_serves_every_declared_session_type_with_its_label_and_launch() {
        // Given
        let host =
            tddy_session_lifecycle::test_util::builtin_coding_agents(&tddy_fs_testing::disk_fs());

        // When
        let served: Vec<(String, String, String)> = session_type_infos(host.agents())
            .into_iter()
            .map(|info| (info.session_type, info.label, info.launch))
            .collect();

        // Then — tddy-coder.yaml's `tool` among the coding agents' CLIs; no `workspace`
        assert_eq!(
            (
                served.contains(&(
                    "tool".to_string(),
                    "Tool".to_string(),
                    "tddy_coder".to_string()
                )),
                served.contains(&(
                    "antigravity-cli".to_string(),
                    "Antigravity".to_string(),
                    "agent_cli".to_string()
                )),
                served.contains(&(
                    "claude-cli".to_string(),
                    "Claude Code".to_string(),
                    "agent_cli".to_string()
                )),
                served
                    .iter()
                    .any(|(session_type, _, _)| session_type == "workspace"),
                served.len(),
            ),
            (true, true, true, false, 9)
        );
    }
}
