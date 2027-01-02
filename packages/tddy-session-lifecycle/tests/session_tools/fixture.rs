// The exec tool ports these suites' hosts are given, which a host needs to launch a project's main,
// `include!`d by each fixture module that builds such a host (an included file, not a module, as
// `../host_git/fixture.rs` is). A tests-only wiring part turns `real-tools` on and its hosts are given
// the tool engine's ports, as the daemon's are; this crate's own suites may not name the engine, so
// theirs are given ports that list one main's tool and refuse to run a tool or record a start.

#[cfg(feature = "real-tools")]
fn suite_session_tools() -> tddy_tool_engine::api::session_tools::SessionTools {
    tddy_tool_engine::session_tools()
}

#[cfg(not(feature = "real-tools"))]
fn suite_session_tools() -> tddy_tool_engine_api::api::session_tools::SessionTools {
    let tools = std::sync::Arc::new(ALaunchOnlyTools);
    tddy_tool_engine_api::api::session_tools::SessionTools {
        local: tools.clone(),
        over_shell: tools.clone(),
        offered: tools.clone(),
        starts: tools,
    }
}

#[cfg(not(feature = "real-tools"))]
struct ALaunchOnlyTools;

#[cfg(not(feature = "real-tools"))]
const NOT_IN_THIS_SUITE: &str = "this suite's host launches mains and runs no tool";

#[cfg(not(feature = "real-tools"))]
fn not_run() -> tddy_tool_engine_api::api::outcome::ToolOutcome {
    tddy_tool_engine_api::api::outcome::ToolOutcome {
        result_json: String::new(),
        is_error: true,
        error_message: NOT_IN_THIS_SUITE.to_string(),
        job_id: String::new(),
        job_running: false,
    }
}

#[cfg(not(feature = "real-tools"))]
#[async_trait::async_trait]
impl tddy_tool_engine_api::api::exec_tools::ExecTools for ALaunchOnlyTools {
    async fn execute(
        &self,
        _call: tddy_tool_engine_api::api::exec_tools::ExecToolCall<'_>,
    ) -> tddy_tool_engine_api::api::outcome::ToolOutcome {
        not_run()
    }
}

#[cfg(not(feature = "real-tools"))]
#[async_trait::async_trait]
impl tddy_tool_engine_api::api::shell_exec_tools::ShellExecTools for ALaunchOnlyTools {
    async fn execute_over(
        &self,
        _shell: std::sync::Arc<dyn tddy_remote_shell_api::api::RemoteShell>,
        _call: tddy_tool_engine_api::api::shell_exec_tools::ShellExecToolCall<'_>,
    ) -> tddy_tool_engine_api::api::outcome::ToolOutcome {
        not_run()
    }
}

#[cfg(not(feature = "real-tools"))]
impl tddy_tool_engine_api::api::offered_tools::OfferedTools for ALaunchOnlyTools {
    fn offered_to(
        &self,
        _query: tddy_tool_engine_api::api::offered_tools::OfferedToolsQuery<'_>,
    ) -> Result<
        Vec<tddy_tool_engine_api::api::catalog::ToolDef>,
        tddy_tool_engine_api::api::offered_tools::OfferedToolsUnknown,
    > {
        Err(
            tddy_tool_engine_api::api::offered_tools::OfferedToolsUnknown(
                NOT_IN_THIS_SUITE.to_string(),
            ),
        )
    }

    fn project_home_allowed_tools(&self) -> Vec<String> {
        vec!["mcp__tddy-tools__ListProjectSessions".to_string()]
    }
}

#[cfg(not(feature = "real-tools"))]
impl tddy_tool_engine_api::api::start_ledger::StartLedgers for ALaunchOnlyTools {
    fn recovered_in_session_dir(
        &self,
        _session_dir: &std::path::Path,
        _fs: std::sync::Arc<dyn tddy_fs_contract::Fs>,
    ) -> anyhow::Result<
        std::sync::Arc<dyn tddy_tool_engine_api::api::start_ledger::SessionStartLedger>,
    > {
        Err(anyhow::anyhow!(NOT_IN_THIS_SUITE))
    }
}
