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
        starts: tools.clone(),
        project_home: tools.clone(),
        reaches: tools.clone(),
        typing: tools,
    }
}

#[cfg(not(feature = "real-tools"))]
#[async_trait::async_trait]
impl tddy_tool_engine_api::api::project_home_tools::ProjectHomeTools for ALaunchOnlyTools {
    async fn execute(
        &self,
        _host: &dyn tddy_tool_engine_api::api::project_home_tools::ProjectHomeHost,
        _call: tddy_tool_engine_api::api::project_home_tools::HomeToolCall<'_>,
    ) -> tddy_tool_engine_contract::ToolOutcome {
        not_run()
    }

    async fn execute_lsp_root(
        &self,
        _roots: &dyn tddy_tool_engine_api::api::lsp_roots::LspRootPort,
        _call: tddy_tool_engine_api::api::project_home_tools::LspRootToolCall<'_>,
    ) -> tddy_tool_engine_contract::ToolOutcome {
        not_run()
    }
}

#[cfg(not(feature = "real-tools"))]
impl tddy_tool_engine_api::api::reach::SessionReaches for ALaunchOnlyTools {
    fn over(
        &self,
        _roots: tddy_tool_engine_api::api::reach::ReachRoots,
    ) -> std::sync::Arc<dyn tddy_tool_engine_api::api::reach::SessionReach> {
        std::sync::Arc::new(ALaunchOnlyTools)
    }
}

#[cfg(not(feature = "real-tools"))]
#[async_trait::async_trait]
impl tddy_tool_engine_api::api::reach::SessionReach for ALaunchOnlyTools {
    fn roots(&self) -> &[std::path::PathBuf] {
        &[]
    }

    fn resolve(&self, _arg_path: &str) -> Result<std::path::PathBuf, String> {
        Err(NOT_IN_THIS_SUITE.to_string())
    }

    fn check_listed(
        &self,
        _files: Option<&dyn tddy_worktree_service_api::api::worktree_files::WorktreeFiles>,
        _path: &std::path::Path,
    ) -> Result<(), String> {
        Err(NOT_IN_THIS_SUITE.to_string())
    }

    fn lsp_root_for(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        _args: &serde_json::Value,
        _added_roots: &[std::path::PathBuf],
    ) -> Result<std::path::PathBuf, String> {
        Err(NOT_IN_THIS_SUITE.to_string())
    }

    async fn execute(
        &self,
        _fs: &dyn tddy_fs_contract::Fs,
        _files: Option<&dyn tddy_worktree_service_api::api::worktree_files::WorktreeFiles>,
        _tool_name: &str,
        _args_json: &str,
    ) -> tddy_tool_engine_contract::ToolOutcome {
        not_run()
    }
}

#[cfg(not(feature = "real-tools"))]
#[async_trait::async_trait]
impl tddy_tool_engine_api::api::typing::TerminalTyping for ALaunchOnlyTools {
    async fn paste_and_submit(
        &self,
        _terminal: &dyn tddy_tool_engine_api::api::typing::TypingTerminal,
        _text: &str,
        _submit_key: &str,
        _bracketed_paste: bool,
    ) -> Result<Option<bool>, String> {
        Err(NOT_IN_THIS_SUITE.to_string())
    }
}

#[cfg(not(feature = "real-tools"))]
struct ALaunchOnlyTools;

#[cfg(not(feature = "real-tools"))]
const NOT_IN_THIS_SUITE: &str = "this suite's host launches mains and runs no tool";

#[cfg(not(feature = "real-tools"))]
fn not_run() -> tddy_tool_engine_contract::ToolOutcome {
    tddy_tool_engine_contract::ToolOutcome {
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
    ) -> tddy_tool_engine_contract::ToolOutcome {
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
    ) -> tddy_tool_engine_contract::ToolOutcome {
        not_run()
    }
}

#[cfg(not(feature = "real-tools"))]
impl tddy_tool_engine_api::api::offered_tools::OfferedTools for ALaunchOnlyTools {
    fn offered_to(
        &self,
        _query: tddy_tool_engine_api::api::offered_tools::OfferedToolsQuery<'_>,
    ) -> Result<
        Vec<tddy_tool_engine_contract::ToolDef>,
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
