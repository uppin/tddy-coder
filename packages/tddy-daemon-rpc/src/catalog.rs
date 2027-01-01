//! Family A — `catalog.CatalogService`.

mod agent_models;
mod agent_rows;
mod ports;
mod subagent_row;

use std::path::PathBuf;
use std::sync::Arc;

use tddy_agent_launch::spec_launch::HostCodingAgents;
use tddy_daemon_kernel_api::api::SessionUserResolver;
use tddy_daemon_kernel_config::DaemonConfig;
use tddy_model_registry_api::api::assistants::RegistryAssistants;
use tddy_session_lifecycle::connection_service::DaemonSessionHost;
use tddy_session_lifecycle::relay_idle::RpcActivity;

/// The four catalogue RPCs: the configured tools and agents, the model registry's assistants, and
/// the idle tracker every call bumps.
pub struct CatalogRpcHandler {
    config: DaemonConfig,
    user_resolver: SessionUserResolver,
    agents: CatalogAgentSources,
    rpc_activity: RpcActivity,
    /// The filesystem port the catalogue's agent and profile loads run through, shared with the
    /// host.
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    /// The brokered runner the model probe runs through on a supervised host.
    user_runner: tddy_spawn::brokered_user_runner::BackendUserRunner,
}

/// Where the catalogue's agents come from: the data directory's `agents/` and `tools/`, the model
/// registry's assistants, and the coding agents the host launches with — the same handle, so a model
/// probe resolves an agent's binary exactly as that agent's launch would (`#agent-tools 19/19`).
struct CatalogAgentSources {
    tddy_data_dir: PathBuf,
    model_registry: Option<Arc<dyn RegistryAssistants>>,
    coding_agents: Arc<HostCodingAgents>,
}

impl CatalogRpcHandler {
    /// A handler sharing `host`'s state — the same model registry and the same idle tracker.
    #[must_use]
    pub fn from_host(host: &DaemonSessionHost) -> Self {
        Self {
            config: host.config().clone(),
            user_resolver: host.user_resolver(),
            agents: CatalogAgentSources {
                tddy_data_dir: host.tddy_data_dir().to_path_buf(),
                model_registry: host.model_registry(),
                coding_agents: host.launch_coding_agents(),
            },
            rpc_activity: host.rpc_activity(),
            fs: host.fs(),
            user_runner: tddy_spawn::brokered_user_runner::BackendUserRunner::new(
                host.spawn_backend(),
                host.fs(),
            ),
        }
    }
}
