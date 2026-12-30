use std::sync::Arc;

use tddy_daemon_sandbox::workspace_tool_sandbox::{
    WorkspaceSandbox, WorkspaceSandboxProvisioner, WorkspaceSandboxSpec,
};
use tddy_sandbox_api::api::SandboxError;

pub(super) fn default_agent_tool_sockets(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> Arc<tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets> {
    // Managed workflows serve a toolcall socket per session, over the same framing.
    let _ = tddy_core::toolcall::install_stdio_framing(tddy_stdio::framing());
    // Jails are bridged over their pipes with it too.
    let _ = tddy_daemon_sandbox::install_stdio_framing(tddy_stdio::framing());
    // And reached through the runner's host relay.
    let _ = tddy_daemon_sandbox::install_host_relay(std::sync::Arc::new(
        tddy_sandbox_runner::RunnerHostRelay,
    ));
    // A jailed session's tool calls run on the tool engine.
    let _ = tddy_daemon_sandbox::install_exec_tools(std::sync::Arc::new(
        tddy_tool_engine::EngineExecTools,
    ));
    Arc::new(
        tddy_daemon_kernel::agent_tool_sockets::AgentToolSockets::new(
            tddy_daemon_kernel::agent_tool_sockets::AgentToolSocketPlacement::PerOsUser,
            tddy_stdio::framing(),
            fs,
        ),
    )
}

/// The roster store of a host that has installed no coding agents yet, over the checkouts
/// `session_agent_clones` holds: an installed registry replaces it (`with_coding_agents`).
pub(super) fn default_session_agent_rosters(
    session_agent_clones: &Arc<tddy_session_agents::session_agent_clone::SessionAgentCloneStore>,
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
) -> Arc<crate::session_agent_roster::SessionAgentRosterStore> {
    Arc::new(crate::session_agent_roster::SessionAgentRosterStore::new(
        Arc::clone(session_agent_clones),
        Arc::new(crate::session_agent_status::SessionAgentActivityStore::new()),
        tddy_agent_launch::host_coding_agents::no_coding_agents(&fs).agents_shared(),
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
    pub(super) worktree_size_calculator:
        Arc<tddy_worktree_service::worktrees::WorktreeSizeCalculator>,
}

pub(super) fn build_host_stores(
    fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    tddy_data_dir: &std::path::Path,
) -> HostStores {
    let demo_vm_state = Arc::new(tokio::sync::Mutex::new(std::collections::HashMap::new()));
    let host_session_sockets = Arc::new(
        super::super::host_session_socket::HostSessionSockets::new(tddy_stdio::framing(), &fs),
    );
    // Built here rather than inline below because the roster store reads it: an entry's
    // `clone_state` is the state of the checkout serving it, and two stores would let a roster
    // report READY for a clone nobody built.
    let session_agent_clones = Arc::new(crate::session_agent_clone::SessionAgentCloneStore::new());
    let worktree_size_calculator = Arc::new(
        tddy_worktree_service::worktrees::WorktreeSizeCalculator::new(
            tddy_worktree_service::worktrees::projects_stats_cache_root(tddy_data_dir),
            tddy_worktree_service::worktrees::DAEMON_SIZE_WALK_PERMITS,
            std::sync::Arc::clone(&fs),
        ),
    );
    HostStores {
        demo_vm_state,
        host_session_sockets,
        session_agent_clones,
        worktree_size_calculator,
    }
}
