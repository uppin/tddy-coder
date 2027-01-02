use std::sync::Arc;

use tddy_daemon_sandbox::api::{
    WorkspaceSandbox, WorkspaceSandboxProvisioner, WorkspaceSandboxSpec,
};
use tddy_sandbox_api::api::SandboxError;
use tddy_stdio_contract::Framing;

pub(super) fn default_agent_tool_sockets(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    framing: &Framing,
) -> Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets> {
    // Managed workflows serve a toolcall socket per session, over the same framing.
    let _ = tddy_core::toolcall::install_stdio_framing(Arc::clone(framing));
    // Jails are bridged over their pipes with it too.
    let _ = tddy_daemon_sandbox::install_stdio_framing(Arc::clone(framing));
    // A jailed session's tool calls run on the tool engine.
    let _ = tddy_daemon_sandbox::install_exec_tools(std::sync::Arc::new(
        tddy_tool_engine::EngineExecTools,
    ));
    Arc::new(
        tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets::new(
            tddy_daemon_kernel::agent_tool_sockets::AgentToolSocketPlacement::PerOsUser,
            Arc::clone(framing),
            fs,
        ),
    )
}

/// The roster store of a host, over the checkouts `session_agent_clones` holds and the coding
/// agents the host was constructed over: a coding agent's row reads its transport and permission
/// policy off its spec. `with_coding_agents` replaces both together.
pub(super) fn default_session_agent_rosters(
    session_agent_clones: &Arc<tddy_session_agents::session_agent_clone::SessionAgentCloneStore>,
    coding_agents: &tddy_agent_launch::spec_launch::HostCodingAgents,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> Arc<crate::session_agent_roster::SessionAgentRosterStore> {
    Arc::new(crate::session_agent_roster::SessionAgentRosterStore::new(
        Arc::clone(session_agent_clones),
        Arc::new(crate::session_agent_status::SessionAgentActivityStore::new()),
        coding_agents.agents_shared(),
        fs,
    ))
}

/// The workspace sandbox provisioner of a host that was handed none: every sandboxed workspace
/// start is refused, naming the builder that installs one. The jail's tools are never run on the
/// host instead.
pub(super) struct NoWorkspaceSandboxProvisioner;

#[async_trait::async_trait]
impl WorkspaceSandboxProvisioner for NoWorkspaceSandboxProvisioner {
    async fn provision(
        &self,
        spec: &WorkspaceSandboxSpec,
    ) -> Result<Arc<dyn WorkspaceSandbox>, SandboxError> {
        Err(SandboxError::InvalidSpec(format!(
            "session {}: this host was given no workspace sandbox provisioner; the program that \
             builds it installs one with `DaemonSessionHost::with_workspace_sandbox_provisioner`",
            spec.session_id
        )))
    }
}

pub(super) struct HostStores {
    pub(super) demo_vm_state: Arc<
        tokio::sync::Mutex<
            std::collections::HashMap<String, tddy_demo_vm_service::activity_hub::DemoVmHandle>,
        >,
    >,
    pub(super) host_session_sockets:
        Arc<tddy_agent_launch::host_session_socket::HostSessionSockets>,
    pub(super) session_agent_clones:
        Arc<tddy_session_agents::session_agent_clone::SessionAgentCloneStore>,
}

pub(super) fn build_host_stores(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    framing: &Framing,
) -> HostStores {
    let demo_vm_state = Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new()));
    let host_session_sockets = Arc::new(
        super::super::host_session_socket::HostSessionSockets::new(Arc::clone(framing), &fs),
    );
    // Built here rather than inline below because the roster store reads it: an entry's
    // `clone_state` is the state of the checkout serving it, and two stores would let a roster
    // report READY for a clone nobody built.
    let session_agent_clones = Arc::new(crate::session_agent_clone::SessionAgentCloneStore::new());
    HostStores {
        demo_vm_state,
        host_session_sockets,
        session_agent_clones,
    }
}
