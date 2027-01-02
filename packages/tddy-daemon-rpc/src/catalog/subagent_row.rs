//! How a resolved agent def becomes the `ListSubagents` row a picker attaches from.
//!
//! Moved from `tddy-session-lifecycle`'s `agent_roster` with the catalogue handlers, its only
//! caller. The id and tool spellings stay there, shared with the roster entry an attach produces.

use tddy_coding_agent_specs_api::api::CodingAgents;
use tddy_service_interface::proto::catalog::SubagentInfo;
use tddy_session_lifecycle::connection_service::{
    agent_kind_to_wire, coding_agent_record, def_tool_names, qualified_agent_id,
};

/// One resolved def as the `ListSubagents` row a picker attaches from.
pub(super) fn subagent_info(
    def: &tddy_discovery_api::api::agent_def::SpecializedAgentDef,
    daemon_instance_id: &str,
) -> Result<SubagentInfo, tddy_changeset_format::session_agent::AgentIdError> {
    Ok(SubagentInfo {
        agent_id: qualified_agent_id(&def.name, daemon_instance_id)?,
        name: def.name.clone(),
        label: def
            .label
            .clone()
            .filter(|s| !s.trim().is_empty())
            .unwrap_or_else(|| def.name.clone()),
        model: def.model.clone(),
        daemon_instance_id: daemon_instance_id.to_string(),
        replaces: tddy_discovery_api::api::subagent::normalize_replaced_tools(&def.replaces),
        tools: def_tool_names(def),
        kind: tddy_service_interface::proto::types::AgentKind::Model as i32,
        harness: String::new(),
        transport: String::new(),
        permission_policy: String::new(),
    })
}

/// One coding agent as the `ListSubagents` row a picker attaches from: the roster entry attaching
/// it produces ([`coding_agent_record`]), spelled for the wire, so the two cannot disagree.
pub(super) fn coding_agent_info(
    def: &tddy_coding_subagent_api::api::CodingAgentDef,
    daemon_instance_id: &str,
    coding_agents: &dyn CodingAgents,
) -> Result<SubagentInfo, tddy_changeset_format::session_agent::AgentIdError> {
    let record = coding_agent_record(def, daemon_instance_id)?;
    let (transport, permission_policy) = record
        .harness
        .as_deref()
        .and_then(|harness| coding_agents.get(harness))
        .map(tddy_coding_subagent_api::api::transport_and_policy_wire_of_spec)
        .unwrap_or_default();
    Ok(SubagentInfo {
        agent_id: record.agent_id,
        label: record.label.unwrap_or_else(|| record.name.clone()),
        name: record.name,
        model: record.model,
        daemon_instance_id: record.daemon_instance_id,
        replaces: record.replaces,
        tools: record.tools,
        kind: agent_kind_to_wire(record.kind) as i32,
        harness: record.harness.unwrap_or_default(),
        transport,
        permission_policy,
    })
}

/// The coding-agent rows of `ListSubagents`, after the model rows: ACP harness profiles, then ACP
/// `allowed_agents` ids. A coding agent named like a model row is dropped with a warning, since two
/// rows with one name would attach as whichever resolved first.
pub(super) fn coding_agent_rows(
    fs: &std::sync::Arc<dyn tddy_fs_contract::Fs>,
    tddy_data_dir: &std::path::Path,
    config: &tddy_daemon_kernel_config::DaemonConfig,
    daemon_instance_id: &str,
    model_rows: &[SubagentInfo],
    coding_agents: &dyn CodingAgents,
) -> Vec<SubagentInfo> {
    tddy_session_lifecycle::connection_service::coding_agent_defs_for(
        fs.as_ref(),
        tddy_data_dir,
        config,
        coding_agents,
    )
    .iter()
    .filter(|def| {
        let taken = model_rows.iter().any(|row| row.name == def.name);
        if taken {
            log::warn!(
                "list_subagents RPC: not advertising coding agent '{}' — a model agent has \
                     that name",
                def.name
            );
        }
        !taken
    })
    .filter_map(
        |def| match coding_agent_info(def, daemon_instance_id, coding_agents) {
            Ok(info) => Some(info),
            Err(e) => {
                log::warn!("list_subagents RPC: not advertising a coding agent — {e}");
                None
            }
        },
    )
    .collect()
}
