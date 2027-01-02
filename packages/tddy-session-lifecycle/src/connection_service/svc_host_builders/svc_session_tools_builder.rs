use crate::connection_service::DaemonSessionHost;
use std::sync::Arc;
use tddy_tool_engine_api::api::session_tools::SessionTools;

impl DaemonSessionHost {
    /// Install what runs and lists this host's sessions' exec tools (builder). Without it a tool
    /// that would run outside a jail, and a jail's listing of its tools, are refused.
    ///
    /// The tool calls of a jailed session run on the same tools, which this hands to
    /// `tddy-daemon-sandbox` for the whole process: the first installation stays.
    #[must_use]
    pub fn with_session_tools(mut self, tools: SessionTools) -> Self {
        self.debug_assert_rpc_families_not_installed("with_session_tools");
        let _ = tddy_daemon_sandbox::install_exec_tools(Arc::clone(&tools.local));
        self.installs.session_tools = Some(tools);
        self
    }
}
