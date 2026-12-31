use tddy_model_registry_api::api::assistants::RegistryAssistants;
use tddy_rpc::Status;

pub async fn agent_def_for_spawn(
    agent: &str,
    caller: &str,
    model_registry: &Option<std::sync::Arc<dyn RegistryAssistants>>,
    state: crate::AgentRosterState<'_>,
) -> Result<Option<tddy_discovery::agent_def::SpecializedAgentDef>, Status> {
    if let Some(registry) = &model_registry {
        // The registry wins over a YAML def of the same name, the same way it does in
        // `resolvable_agent_defs`.
        if let Some(def) = registry.agent_def_with_credential(agent, caller).await? {
            return Ok(Some(def));
        }
    }
    let agents_dir = state.tddy_data_dir.join("agents");
    Ok(
        tddy_discovery::agent_def::resolve_agent_defs(&**state.fs, &agents_dir)
            .into_iter()
            .find(|d| d.name == agent),
    )
}
